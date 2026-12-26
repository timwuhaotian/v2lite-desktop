//! v2lite 自我更新：读 `main` 上的 `releases/latest.toml`，发现新版本就下载 zip、核对校验和、
//! Developer ID 团队签名与 Apple 公证，退出时换掉正在运行的应用包，下次打开即为新版。
//! ad-hoc 或未公证的包一律拒绝，绝不自动安装。

use std::{
    ffi::OsStr,
    fs,
    io::Read as _,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::process::CommandExt as _;

use gpui::{App, AppContext as _, Global, PromptLevel, Window};
use serde::Deserialize;

/// 发布文件在 `main` 上，raw 主机直接给出字节；`github.com/<repo>/raw/...` 在边缘节点会 504，
/// 所以从不走那条路。
const MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/timwuhaotian/v2lite-desktop/main/releases/latest.toml";
/// 测试钩子：环境变量可覆盖清单与 zip 地址（例如 `file://` 本地路径）。
const MANIFEST_URL_ENV: &str = "V2LITE_UPDATE_MANIFEST_URL";
const ZIP_URL_ENV: &str = "V2LITE_UPDATE_ZIP_URL";
/// 启动后先等一会，不跟启动流程抢网络。
const FIRST_CHECK: Duration = Duration::from_secs(5);
/// 桌面应用一开一整天；几小时查一次，闲时 CPU 为零。
const CHECK_EVERY: Duration = Duration::from_hours(6);
/// 下载时轮询子进程的间隔（工作线程，不是界面轮询）。
const POLL: Duration = Duration::from_millis(100);
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
/// 发布用的 Developer ID 团队号。自动更新只认这个团队签出、并经 Apple 公证的包。
const TEAM_ID: &str = "43VLF3KTFZ";
/// 本应用的 Bundle ID。自动更新只安装这个标识的包，防止错装别的应用。
const BUNDLE_ID: &str = "com.v2lite.app";

/// `releases/latest.toml`：本次发布的版本号、下载地址和 zip 的 SHA-256。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: String,
    sha256: String,
    url: String,
}

impl Manifest {
    /// 解析清单文本；不是清单就报错。
    fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|err| format!("latest.toml: {err}"))
    }
}

/// `major.minor.patch`，按数字比较。
fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.trim().split('.').map(|part| part.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

/// `candidate` 是否比 `current` 新；读不出来的不算新。
fn is_newer(candidate: &str, current: &str) -> bool {
    matches!(
        (parse_version(candidate), parse_version(current)),
        (Some(candidate), Some(current)) if candidate > current
    )
}

/// 运行 `program`；失败给它的标准错误，否则给它的标准输出。
fn run(program: &str, args: &[&OsStr]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("{program}: {err}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    Err(failure(program, output.status, &output.stderr))
}

/// 把命令失败说成人话：标准错误已带程序名就不重复，否则补上。
fn failure(program: &str, status: ExitStatus, stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let name = Path::new(program).file_name().unwrap_or_default().display();
    let why = stderr.trim();
    match why.strip_prefix(&format!("{name}: ")) {
        // curl 自己会写 "curl: (56) …"，说两遍没有帮助。
        Some(_) => why.to_owned(),
        None if why.is_empty() => {
            curl_hint(program, status).unwrap_or_else(|| format!("{name}: {status}"))
        }
        None => format!("{name}: {why}"),
    }
}

/// curl 静默退出的白话解释：`-sS` 下有些失败什么都不打印。其他程序、其他退出码给 `None`。
fn curl_hint(program: &str, status: ExitStatus) -> Option<String> {
    if Path::new(program)
        .file_name()
        .is_none_or(|name| name != "curl")
    {
        return None;
    }
    let hint = match status.code() {
        Some(6 | 7) => {
            format!(
                "Couldn't reach the update server — check your connection (curl exit {})",
                status.code().unwrap_or_default()
            )
        }
        Some(28) => {
            "The update server is taking too long — try again later (curl exit 28)".to_owned()
        }
        _ => return None,
    };
    Some(hint)
}

/// `curl -D` 头部转储里最后一个响应给出的正文长度；重定向的响应在前面。
fn content_length(headers: &str) -> Option<u64> {
    let last = headers
        .rsplit_once("\nHTTP/")
        .map_or(headers, |(_, last)| last);
    last.lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse().ok())?
        })
        .filter(|&size| size > 0)
}

/// 用 curl 把 `url` 下载到 `to`，头部写到旁边的 `.headers` 文件，收尾就删；有
/// `Content-Length` 时核对下全了。
fn download(url: &str, to: &Path) -> Result<(), String> {
    const CURL: &str = "/usr/bin/curl";
    let headers = to.with_extension("headers");
    let mut curl = Command::new(CURL)
        .args(["-fsSL", "--max-time", "900", "-D"])
        .arg(&headers)
        .arg("-o")
        .arg(to)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("{CURL}: {err}"))?;
    let status = loop {
        match curl.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(POLL),
            Err(err) => return Err(format!("{CURL}: {err}")),
        }
    };
    let got = fs::metadata(to).map_or(0, |file| file.len());
    let total = fs::read_to_string(&headers)
        .ok()
        .and_then(|headers| content_length(&headers));
    let _ = fs::remove_file(&headers);
    if !status.success() {
        let mut stderr = Vec::new();
        if let Some(mut pipe) = curl.stderr.take() {
            let _ = pipe.read_to_end(&mut stderr);
        }
        return Err(failure(CURL, status, &stderr));
    }
    if let Some(total) = total.filter(|&total| got < total) {
        return Err(format!(
            "the download is incomplete ({got} of {total} bytes)"
        ));
    }
    Ok(())
}

/// 取 `url` 的文本。
fn fetch_text(url: &str) -> Result<String, String> {
    run(
        "/usr/bin/curl",
        &[
            "-fsSL".as_ref(),
            "--max-time".as_ref(),
            "30".as_ref(),
            url.as_ref(),
        ],
    )
}

/// 读 `url` 上的清单。
fn fetch_manifest(url: &str) -> Result<Manifest, String> {
    Manifest::parse(&fetch_text(url)?)
}

/// `app` 的 `Info.plist` 显示的版本号。
fn bundle_version(app: &Path) -> Result<String, String> {
    let plist = app.join("Contents/Info.plist");
    run(
        "/usr/libexec/PlistBuddy",
        &[
            "-c".as_ref(),
            "Print :CFBundleShortVersionString".as_ref(),
            plist.as_os_str(),
        ],
    )
}

/// `app` 的 Info.plist 里的 Bundle ID。
fn bundle_id(app: &Path) -> Result<String, String> {
    let plist = app.join("Contents/Info.plist");
    run(
        "/usr/libexec/PlistBuddy",
        &[
            "-c".as_ref(),
            "Print :CFBundleIdentifier".as_ref(),
            plist.as_os_str(),
        ],
    )
}

/// 把 `bundle` 注册进 `LaunchServices`，并碰一下修改时间让系统重读。`install` 的改名换包绕过
/// 了访达，不这样做系统会一直用旧记录——旧版本号，通知里也是旧图标。尽力而为：走到这里更新
/// 本身已经成功。
fn register_bundle(bundle: &Path) {
    if let Err(err) = run("/usr/bin/touch", &[bundle.as_os_str()]) {
        log::warn!("touching {}: {err}", bundle.display());
    }
    if let Err(err) = run(LSREGISTER, &["-f".as_ref(), bundle.as_os_str()]) {
        log::warn!(
            "re-registering {} with LaunchServices: {err}",
            bundle.display()
        );
    }
}

/// 把 `app` 从 `LaunchServices` 里删掉。下载的暂存副本也注册过，而且和正式包共用 bundle id；
/// 不清会攒出一堆死记录。尽力而为：残留一条只是垃圾，无害。
fn unregister(app: &Path) {
    if let Err(err) = run(LSREGISTER, &["-u".as_ref(), app.as_os_str()]) {
        log::debug!("unregistering {} from LaunchServices: {err}", app.display());
    }
}

/// 核对 `app` 是清单里的 `version`、Bundle ID 是 `com.v2lite.app`、由发布团队签名（Developer ID）并经 Apple 公证。
/// 不满足任何一条就拒绝，ad-hoc 包不会走到安装那一步。
fn verify(app: &Path, version: &str) -> Result<(), String> {
    let shown = bundle_version(app)?;
    if shown != version {
        return Err(format!("the download is v2lite {shown}, not {version}"));
    }
    let id = bundle_id(app)?;
    if id != BUNDLE_ID {
        return Err(format!("the download's bundle id is {id}, not {BUNDLE_ID}"));
    }
    let requirement = format!(
        "=anchor apple generic and identifier \"{BUNDLE_ID}\" and certificate leaf[subject.OU] = \"{TEAM_ID}\""
    );
    run(
        "/usr/bin/codesign",
        &[
            "--verify".as_ref(),
            "--deep".as_ref(),
            "--strict".as_ref(),
            "-R".as_ref(),
            requirement.as_ref(),
            app.as_os_str(),
        ],
    )
    .map_err(|err| format!("download isn't signed by the v2lite Developer ID team ({err})"))?;
    run(
        "/usr/sbin/spctl",
        &[
            "--assess".as_ref(),
            "--type".as_ref(),
            "execute".as_ref(),
            app.as_os_str(),
        ],
    )
    .map_err(|err| format!("Apple hasn't notarized the download ({err})"))?;
    unregister(app);
    Ok(())
}

/// 把 `zip_url` 的压缩包下载进 `dir`，对着 `manifest` 校验和、版本与签名，返回解出来的应用包。
/// 顶层就是 `v2lite.app/`，用 `ditto` 解开，没有挂载、弹出这回事。同版本已就绪的暂存包复用。
fn stage(manifest: &Manifest, dir: &Path) -> Result<PathBuf, String> {
    let version = &manifest.version;
    let zip_url = zip_url(manifest);
    let app = dir.join("v2lite.app");
    if app.exists() && verify(&app, version).is_ok() {
        return Ok(app);
    }
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let zip = dir.join("v2lite-macos-arm64.zip");
    download(&zip_url, &zip)?;
    let sum = run(
        "/usr/bin/shasum",
        &["-a".as_ref(), "256".as_ref(), zip.as_os_str()],
    )?;
    if !sum
        .split_whitespace()
        .next()
        .is_some_and(|sum| sum.eq_ignore_ascii_case(&manifest.sha256))
    {
        return Err("the download doesn't match its checksum".to_owned());
    }
    run(
        "/usr/bin/ditto",
        &[
            "-x".as_ref(),
            "-k".as_ref(),
            zip.as_os_str(),
            dir.as_os_str(),
        ],
    )?;
    let _ = fs::remove_file(&zip);
    verify(&app, version).inspect_err(|_| {
        let _ = fs::remove_dir_all(&app);
    })?;
    Ok(app)
}

/// 用 `staged` 换掉 `bundle`：先复制到旁边的 `.new`、校验复制后的 `.new`，再两次改名换包，
/// 全程不动唯一备份。失败时原包留在原位（或完整躺在 `.old`），运行中的应用不受影响。
fn install_checked<F, R>(
    staged: &Path,
    bundle: &Path,
    verify_new: F,
    rename: R,
) -> Result<(), String>
where
    F: Fn(&Path) -> Result<(), String>,
    R: Fn(&Path, &Path) -> std::io::Result<()>,
{
    let (Some(parent), Some(name)) = (bundle.parent(), bundle.file_name()) else {
        return Err(format!("{}: not an app", bundle.display()));
    };
    let name = name.to_string_lossy();
    let new = parent.join(format!(".{name}.new"));
    let old = parent.join(format!(".{name}.old"));
    // `.new` 只是更新副本可以清；`.old` 可能是上次回滚失败留下的唯一旧包备份，绝不盲删。
    let _ = fs::remove_dir_all(&new);
    if old.exists() {
        if bundle.exists() {
            // 原包与遗留备份同时存在，来源不明：两个都保留，拒绝换包。
            return Err(format!(
                "发现上次更新遗留的备份 {}，为避免误删备份已停止换包（当前应用包未改动）",
                old.display()
            ));
        }
        // 上次原包已被移到 .old 却没换回去：先把它安全还原，再谈本次升级。
        if let Err(err) = rename(&old, bundle) {
            return Err(format!(
                "上次更新留下的原包备份未能恢复，已原样保留在 {}（{err}），拒绝继续换包",
                old.display()
            ));
        }
        log::info!("restored leftover backup to {}", bundle.display());
    }
    if let Err(err) = run("/usr/bin/ditto", &[staged.as_os_str(), new.as_os_str()]) {
        let _ = fs::remove_dir_all(&new);
        return Err(err);
    }
    // 先校验复制出来的新包本身；不过关直接删新副本，绝不动原包。
    if let Err(err) = verify_new(&new) {
        let _ = fs::remove_dir_all(&new);
        return Err(format!("copied update failed verification: {err}"));
    }
    if let Err(err) = rename(bundle, &old) {
        let _ = fs::remove_dir_all(&new);
        return Err(format!("{}: {err}", bundle.display()));
    }
    if let Err(err) = rename(&new, bundle) {
        match rename(&old, bundle) {
            Ok(()) => {
                // 原包已回到原位；`.new` 只是没换进去的新副本，可以清掉。
                let _ = fs::remove_dir_all(&new);
            }
            Err(restore_err) => {
                // `.old` 此刻是唯一一份完整的旧包，绝不删它；`.new` 也留着供人工恢复。
                log::error!(
                    "swap failed and restoring backup failed: original app is at {} ({restore_err}); new copy kept at {} ({err})",
                    old.display(),
                    new.display(),
                );
                return Err(format!(
                    "换包失败且恢复原包失败，旧包完整备份在 {}：{err}",
                    old.display()
                ));
            }
        }
        return Err(format!("{}: {err}", bundle.display()));
    }
    // 新包已在原位，这时删旧包备份才是安全的。
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

#[cfg(test)]
fn install(staged: &Path, bundle: &Path) -> Result<(), String> {
    install_checked(staged, bundle, |_| Ok(()), |from, to| fs::rename(from, to))
}

/// v2lite 能否在 `dir` 里建文件——换包需要这个权限。
fn writable(dir: &Path) -> Result<(), String> {
    let probe = dir.join(format!(".v2lite-update-{}", std::process::id()));
    fs::create_dir(&probe)
        .and_then(|()| fs::remove_dir(&probe))
        .map_err(|err| format!("v2lite can't replace itself in {} ({err})", dir.display()))
}

/// `~/Library/Caches/v2lite/update`：zip、解包和暂存包都放这里。
fn cache_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Caches/v2lite/update"))
        .ok_or_else(|| "no home directory".to_owned())
}

/// 清单地址，环境变量可覆盖。
fn manifest_url() -> String {
    std::env::var(MANIFEST_URL_ENV).unwrap_or_else(|_| MANIFEST_URL.to_owned())
}

/// zip 地址：取清单里的 `url`，测试钩子 `V2LITE_UPDATE_ZIP_URL` 可覆盖。
fn zip_url(manifest: &Manifest) -> String {
    std::env::var(ZIP_URL_ENV).unwrap_or_else(|_| manifest.url.clone())
}

/// `exe` 所在的应用包，v2lite 可以换掉的那种：不是裸二进制（`cargo run`），不是压缩包里的
/// 副本，也不是被门禁挪到只读处的转位副本。
fn replaceable_bundle(exe: &Path) -> Result<PathBuf, &'static str> {
    let bundle = exe
        .parent()
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(|dir| dir.parent()?.parent())
        .filter(|bundle| bundle.extension().is_some_and(|ext| ext == "app"))
        .ok_or("v2lite isn't running from v2lite.app")?;
    let path = bundle.to_string_lossy();
    if path.starts_with("/Volumes/") || path.contains("/AppTranslocation/") {
        return Err("v2lite is running from the disk image: drag it to Applications first");
    }
    Ok(bundle.to_owned())
}

/// 已校验、等 v2lite 退出的新版。
#[derive(Clone)]
struct Ready {
    version: String,
    app: PathBuf,
    bundle: PathBuf,
}

enum Found {
    UpToDate,
    Ready(Ready),
}

/// 一次检查，从头到尾；会阻塞，所以在后台线程跑。
fn find(current: &str) -> Result<Found, String> {
    let exe = std::env::current_exe().map_err(|err| format!("{err}"))?;
    let bundle = replaceable_bundle(&exe)?;
    let manifest = fetch_manifest(&manifest_url())?;
    if !is_newer(&manifest.version, current) {
        return Ok(Found::UpToDate);
    }
    writable(bundle.parent().unwrap_or(&bundle))?;
    let app = stage(&manifest, &cache_dir()?)?;
    Ok(Found::Ready(Ready {
        version: manifest.version,
        app,
        bundle,
    }))
}

#[derive(Default)]
struct Updater {
    /// 进行中的检查。
    checking: bool,
    /// 有人点了「检查更新…」，结果要弹给他。
    asked: bool,
    ready: Option<Ready>,
    /// 「立即更新」：退出后重开新版本。
    reopen: bool,
}

impl Global for Updater {}

/// 注册全局状态、定时自动检查（启动 5 秒后首次，之后每 6 小时）、退出时安装。
pub fn init(cx: &mut gpui::App) {
    cx.set_global(Updater::default());
    gpui::App::on_app_quit(cx, |cx| {
        install_on_quit(cx);
        std::future::ready(())
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut wait = FIRST_CHECK;
        loop {
            cx.background_executor().timer(wait).await;
            wait = CHECK_EVERY;
            if cx.update(|cx| check(false, cx)).is_err() {
                return;
            }
        }
    })
    .detach();
}

/// 菜单动作「检查更新…」的处理：已有就绪更新时询问是否立即更新，否则启动检查并弹结果。
pub fn check_from_menu(window: &mut gpui::Window, cx: &mut gpui::App) {
    if let Some(version) = cx
        .try_global::<Updater>()
        .and_then(|updater| updater.ready.as_ref())
        .map(|ready| ready.version.clone())
    {
        ask_install(&version, window, cx);
        return;
    }
    check(true, cx);
}

/// 同上，但从菜单栏触发（没有窗口参数，自己找窗口）；没有窗口就静默检查。
pub fn check_from_tray(cx: &mut gpui::App) {
    let Some(&handle) = cx.windows().first() else {
        check(false, cx);
        return;
    };
    let _ = cx.update_window(handle, |_, window, cx| check_from_menu(window, cx));
}

/// 一次检查的入口：已有就绪更新就只问装不装，否则并入进行中的检查，没有就开始。
fn check(asked: bool, cx: &mut App) {
    if let Some(version) = cx
        .try_global::<Updater>()
        .and_then(|updater| updater.ready.as_ref())
        .map(|ready| ready.version.clone())
    {
        if asked {
            ask_first_window(&version, cx);
        }
        return;
    }
    let updater = cx.global_mut::<Updater>();
    updater.asked |= asked;
    if !updater.checking {
        start(cx);
    }
}

/// 在后台线程开始检查，结果回到主循环的 `checked`。
fn start(cx: &mut App) {
    cx.global_mut::<Updater>().checking = true;
    let found = cx
        .background_executor()
        .spawn(async move { find(env!("CARGO_PKG_VERSION")) });
    cx.spawn(async move |cx| {
        let found = found.await;
        let _ = cx.update(|cx| checked(found, cx));
    })
    .detach();
}

/// 检查结果：就绪就提示更新（后台检查也一样，用户只可能从这里知道）；手动检查再答「已是最新」
/// 或失败原因。
fn checked(found: Result<Found, String>, cx: &mut App) {
    let updater = cx.global_mut::<Updater>();
    updater.checking = false;
    let asked = std::mem::take(&mut updater.asked);
    match found {
        Ok(Found::Ready(ready)) => {
            log::info!("v2lite {} is ready to install", ready.version);
            let version = ready.version.clone();
            cx.global_mut::<Updater>().ready = Some(ready);
            ask_first_window(&version, cx);
        }
        Ok(Found::UpToDate) => {
            if asked {
                tell(
                    &format!("已是最新版本（{}）", env!("CARGO_PKG_VERSION")),
                    cx,
                );
            }
        }
        Err(err) => {
            log::warn!("update check: {err}");
            if asked {
                tell(&format!("更新失败：{err}"), cx);
            }
        }
    }
}

/// 在第一个窗口上问「发现新版本」；没有窗口就不打扰。
fn ask_first_window(version: &str, cx: &mut App) {
    let Some(&handle) = cx.windows().first() else {
        return;
    };
    let _ = cx.update_window(handle, |_, window, cx| ask_install(version, window, cx));
}

/// 在 `window` 上问「发现新版本」：选「立即更新」就退出并安装，重开即新版。
fn ask_install(version: &str, window: &mut Window, cx: &mut App) {
    let detail =
        format!("发现新版本 v2lite {version}。点击「立即更新」退出并安装，重新打开即为新版本。");
    let answer = window.prompt(
        PromptLevel::Info,
        "v2lite",
        Some(&detail),
        &["立即更新", "稍后"],
        cx,
    );
    cx.spawn(async move |cx| {
        if matches!(answer.await, Ok(0)) {
            let _ = cx.update(|cx| {
                cx.global_mut::<Updater>().reopen = true;
                cx.quit();
            });
        }
    })
    .detach();
}

/// 在第一个窗口弹一个只带「好」的提示；没有窗口就跳过。
fn tell(detail: &str, cx: &mut App) {
    let Some(&handle) = cx.windows().first() else {
        return;
    };
    let _ = cx.update_window(handle, |_, window, cx| {
        drop(window.prompt(PromptLevel::Info, "v2lite", Some(detail), &["好"], cx));
    });
}

/// 退出时换上就绪的更新；勾了重开就在本进程结束后重新打开。
fn install_on_quit(cx: &mut App) {
    let Some(updater) = cx.try_global::<Updater>() else {
        return;
    };
    let Some(ready) = updater.ready.clone() else {
        return;
    };
    let reopen = updater.reopen;
    // 磁盘上的包可能已被人手工换过（维护者手动装了新版）：更新的留着，过期的下载丢掉。
    let on_disk = bundle_version(&ready.bundle).ok();
    let stale = on_disk
        .as_deref()
        .is_some_and(|on_disk| !is_newer(&ready.version, on_disk));
    if stale {
        log::info!(
            "v2lite {} is installed already; not replacing it with {}",
            on_disk.unwrap_or_default(),
            ready.version
        );
    } else {
        let installed = install_ready(&ready.app, &ready.version, &ready.bundle);
        // 防止注册落在暂存副本自己那次之后，再删一遍。
        unregister(&ready.app);
        if let Some(dir) = ready.app.parent() {
            let _ = fs::remove_dir_all(dir);
        }
        if !installed {
            // 换包没成功就保留磁盘上的现状；磁盘上若已是手工装的新版，也不拿旧状态覆盖它。
            log::warn!("update to v2lite {} was not installed", ready.version);
        }
    }
    if reopen {
        open_after_exit(&ready.bundle);
    }
}

/// 安装前再验一次暂存包（防止暂存期间缓存里的包被篡改或替换），过了才原子换包。
/// 失败时不动磁盘上的应用包，并返回 `false`。
fn install_ready(staged: &Path, version: &str, bundle: &Path) -> bool {
    // 先验暂存包本体；换包前还会再验复制出来的 `.new`。
    if let Err(err) = verify(staged, version) {
        log::error!("staged update failed re-verification before install: {err}");
        return false;
    }
    if let Err(err) = install_checked(
        staged,
        bundle,
        |app| verify(app, version),
        |from, to| fs::rename(from, to),
    ) {
        log::error!("installing v2lite {version}: {err}");
        return false;
    }
    register_bundle(bundle);
    true
}

/// 本进程退出后重新打开 `bundle`：`sh` 等本进程的 pid 消失，再 `open`。独立进程组：关掉启动
/// 它的终端不能连带杀掉等待者（和重新打开的 v2lite）。
fn open_after_exit(bundle: &Path) {
    let script = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open "$2""#;
    let mut waiter = Command::new("/bin/sh");
    waiter
        .args(["-c", script, "sh"])
        .arg(std::process::id().to_string())
        .arg(bundle)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    waiter.process_group(0);
    if let Err(err) = waiter.spawn() {
        log::error!("reopening v2lite: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_newer_should_compare_numbers_not_text() {
        assert_eq!(
            [
                is_newer("0.0.10", "0.0.9"),
                is_newer("0.1.0", "0.0.99"),
                is_newer("0.0.5", "0.0.5"),
                is_newer("0.0.4", "0.0.5"),
                is_newer("0.0.x", "0.0.5"),
                is_newer("0.0.6.1", "0.0.5"),
            ],
            [true, true, false, false, false, false]
        );
    }

    #[test]
    fn manifest_should_parse_and_reject_unknown_keys() {
        let text =
            "version = \"0.0.6\"\nsha256 = \"ab\"\nurl = \"https://example.com/v2lite.zip\"\n";
        assert_eq!(
            Manifest::parse(text),
            Ok(Manifest {
                version: "0.0.6".into(),
                sha256: "ab".into(),
                url: "https://example.com/v2lite.zip".into()
            })
        );
        assert!(Manifest::parse("version = \"0.0.6\"\nsha256 = \"ab\"\n").is_err());
        assert!(Manifest::parse(&format!("{text}extra = 1\n")).is_err());
    }

    #[test]
    fn the_release_urls_should_come_from_the_raw_host() {
        // github.com/<repo>/raw/<branch>/<file> 在 GitHub 边缘节点会 504，所以都走 raw 主机。
        assert!(MANIFEST_URL.starts_with("https://raw.githubusercontent.com/"));
    }

    #[test]
    fn a_failure_should_not_name_the_program_twice() {
        let status = match Command::new("/usr/bin/false").status() {
            Ok(status) => status,
            Err(err) => panic!("取退出状态失败：{err}"),
        };
        assert_eq!(
            failure(
                "/usr/bin/curl",
                status,
                b"curl: (56) The requested URL returned error: 504\n",
            ),
            "curl: (56) The requested URL returned error: 504"
        );
        assert_eq!(
            failure("/usr/bin/curl", status, b""),
            "curl: exit status: 1"
        );
        assert_eq!(
            failure("/usr/bin/codesign", status, b"bundle not signed\n"),
            "codesign: bundle not signed"
        );
    }

    #[test]
    fn curl_exits_should_say_what_happened_in_plain_language() {
        let status = |code: i32| match Command::new("/bin/sh")
            .args(["-c", &format!("exit {code}")])
            .status()
        {
            Ok(status) => status,
            Err(err) => panic!("取退出状态失败：{err}"),
        };
        assert_eq!(
            failure("/usr/bin/curl", status(6), b""),
            "Couldn't reach the update server — check your connection (curl exit 6)"
        );
        assert_eq!(
            failure("/usr/bin/curl", status(7), b""),
            "Couldn't reach the update server — check your connection (curl exit 7)"
        );
        assert_eq!(
            failure("/usr/bin/curl", status(28), b""),
            "The update server is taking too long — try again later (curl exit 28)"
        );
        // 其他退出码保持原样。
        assert_eq!(
            failure("/usr/bin/curl", status(1), b""),
            "curl: exit status: 1"
        );
    }

    #[test]
    fn content_length_should_be_the_last_responses() {
        let redirected = "HTTP/2 302 \r\ncontent-length: 0\r\n\r\nHTTP/2 200 \r\nContent-Length: 4570610\r\n\r\n";
        assert_eq!(
            [
                content_length(redirected),
                content_length("HTTP/2 302 \r\ncontent-length: 0\r\n\r\n"),
                content_length("HTTP/2 302 \r\ncontent-length: 9\r\n\r\nHTTP/2 200 \r\n"),
                content_length("Content-Length: 94\r\nAccept-ranges: bytes\r\n"),
            ],
            [Some(4_570_610), None, None, Some(94)]
        );
    }

    #[test]
    fn only_an_installed_bundle_should_be_replaceable() {
        let bundle = |exe: &str| replaceable_bundle(Path::new(exe)).ok();
        assert_eq!(
            [
                bundle("/Applications/v2lite.app/Contents/MacOS/v2lite"),
                bundle("/Users/me/code/v2lite-desktop/target/release/v2lite"),
                bundle("/Volumes/v2lite/v2lite.app/Contents/MacOS/v2lite"),
                bundle(
                    "/private/var/folders/x/AppTranslocation/1/d/v2lite.app/Contents/MacOS/v2lite"
                ),
            ],
            [
                Some(PathBuf::from("/Applications/v2lite.app")),
                None,
                None,
                None
            ]
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("v2lite-update-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        match fs::create_dir_all(&dir) {
            Ok(()) => dir,
            Err(err) => panic!("建临时目录失败：{err}"),
        }
    }

    fn fake_app(at: &Path, version: &str) {
        if let Err(err) = fs::create_dir_all(at.join("Contents/MacOS")) {
            panic!("建假应用目录失败：{err}");
        }
        if let Err(err) = fs::write(at.join("Contents/MacOS/v2lite"), version) {
            panic!("写假应用失败：{err}");
        }
    }

    fn fake_app_version(at: &Path) -> String {
        match fs::read_to_string(at.join("Contents/MacOS/v2lite")) {
            Ok(text) => text,
            Err(err) => panic!("读假应用失败：{err}"),
        }
    }

    #[test]
    fn install_should_swap_the_bundle_and_leave_nothing_beside_it() {
        let dir = scratch("install");
        let (bundle, staged) = (dir.join("Apps/v2lite.app"), dir.join("cache/v2lite.app"));
        fake_app(&bundle, "old");
        fake_app(&staged, "new");
        if let Err(err) = install(&staged, &bundle) {
            panic!("安装失败：{err}");
        }
        let mut left: Vec<_> = match fs::read_dir(dir.join("Apps")) {
            Ok(entries) => entries
                .map(|entry| match entry {
                    Ok(entry) => entry.file_name(),
                    Err(err) => panic!("读目录项失败：{err}"),
                })
                .collect(),
            Err(err) => panic!("读目录失败：{err}"),
        };
        left.sort();
        assert_eq!(
            (fake_app_version(&bundle), left),
            (
                "new".to_owned(),
                vec![std::ffi::OsString::from("v2lite.app")]
            )
        );
    }

    #[test]
    fn install_should_keep_the_old_app_when_the_new_one_is_missing() {
        let dir = scratch("missing");
        let bundle = dir.join("v2lite.app");
        fake_app(&bundle, "old");
        assert!(install(&dir.join("nowhere/v2lite.app"), &bundle).is_err());
        assert_eq!(fake_app_version(&bundle), "old");
    }

    #[test]
    fn download_should_fetch_every_byte_and_fail_on_a_missing_file() {
        let dir = scratch("download");
        let source = dir.join("source.zip");
        if let Err(err) = fs::write(&source, b"v2lite-update") {
            panic!("写源文件失败：{err}");
        }
        let url = format!(
            "file://{}",
            match fs::canonicalize(&source) {
                Ok(path) => path.display().to_string(),
                Err(err) => panic!("取源文件路径失败：{err}"),
            }
        );
        let to = dir.join("got.zip");
        if let Err(err) = download(&url, &to) {
            panic!("下载失败：{err}");
        }
        let got = match fs::read(&to) {
            Ok(bytes) => bytes,
            Err(err) => panic!("读下载结果失败：{err}"),
        };
        assert_eq!(
            (got, to.with_extension("headers").exists()),
            (b"v2lite-update".to_vec(), false)
        );
        let missing = download("file:///nowhere/v2lite.zip", &to);
        assert!(missing.is_err_and(|err| err.starts_with("curl: ")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn verify_should_reject_an_ad_hoc_download_even_when_its_version_matches() {
        let dir = scratch("adhoc-verify");
        let app = dir.join("v2lite.app");
        fake_app(&app, "9.9.9");
        fs::write(
            app.join("Contents/Info.plist"),
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>9.9.9</string></dict></plist>\n",
        )
        .unwrap_or_else(|e| panic!("写 Info.plist 失败: {e}"));
        run(
            "/usr/bin/codesign",
            &[
                "--force".as_ref(),
                "--sign".as_ref(),
                "-".as_ref(),
                app.as_os_str(),
            ],
        )
        .unwrap_or_else(|e| panic!("ad-hoc 签名失败: {e}"));
        assert!(verify(&app, "9.9.9").is_err(), "ad-hoc 包必须拒绝");
        assert!(verify(&app, "9.9.8").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    fn write_plist(app: &Path, version: &str, id: &str) {
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleShortVersionString</key><string>{version}</string><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>\n"
        );
        if let Err(err) = fs::write(app.join("Contents/Info.plist"), text.as_bytes()) {
            panic!("写 Info.plist 失败: {err}");
        }
    }

    #[cfg(target_os = "macos")]
    fn ad_hoc_sign(app: &Path) {
        if let Err(err) = run(
            "/usr/bin/codesign",
            &[
                "--force".as_ref(),
                "--deep".as_ref(),
                "--sign".as_ref(),
                "-".as_ref(),
                app.as_os_str(),
            ],
        ) {
            panic!("ad-hoc 签名失败: {err}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn verify_should_reject_a_wrong_bundle_id() {
        let dir = scratch("wrong-id");
        let app = dir.join("v2lite.app");
        fake_app(&app, "9.9.9");
        write_plist(&app, "9.9.9", "com.example.other");
        ad_hoc_sign(&app);
        match verify(&app, "9.9.9") {
            Ok(()) => panic!("错误 Bundle ID 不该通过校验"),
            Err(err) => assert!(err.contains("bundle id"), "unexpected error: {err}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn install_ready_should_keep_current_app_when_staged_fails_reverification() {
        let dir = scratch("reverify-fail");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&bundle, "current-app");
        fake_app(&staged, "tampered-staged");
        write_plist(&bundle, "0.2.1", BUNDLE_ID);
        write_plist(&staged, "9.9.9", BUNDLE_ID);

        assert!(
            !install_ready(&staged, "9.9.9", &bundle),
            "未通过重验绝不能换包"
        );
        assert_eq!(fake_app_version(&bundle), "current-app");
        let left: Vec<_> = fs::read_dir(&apps)
            .unwrap_or_else(|e| panic!("读目录失败: {e}"))
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()
            .unwrap_or_else(|e| panic!("读目录失败: {e}"));
        assert_eq!(
            left,
            vec![std::ffi::OsString::from("v2lite.app")],
            "目录里不该有换包残留"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn install_should_keep_old_bundle_when_staging_copy_fails() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = scratch("install-fail");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&bundle, "old-content");
        fake_app(&staged, "new-content");
        // 父目录只读：换包前的复制阶段就失败，原包必须原封不动。
        let ro = fs::Permissions::from_mode(0o555);
        if let Err(err) = fs::set_permissions(&apps, ro) {
            panic!("设只读失败: {err}");
        }
        let res = install(&staged, &bundle);
        let _ = fs::set_permissions(&apps, fs::Permissions::from_mode(0o755));
        assert!(res.is_err(), "只读目录下换包应当失败");
        assert_eq!(fake_app_version(&bundle), "old-content");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_verify_copied_new_bundle_before_moving_old() {
        use std::cell::RefCell;
        let dir = scratch("verify-copied");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&bundle, "old-content");
        fake_app(&staged, "new-content");
        let seen: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
        let res = install_checked(
            &staged,
            &bundle,
            |copied: &Path| {
                seen.borrow_mut().push(copied.to_path_buf());
                Err("injected check failure".to_owned())
            },
            |from: &Path, to: &Path| fs::rename(from, to),
        );
        assert!(res.is_err(), "复制后校验失败应当报错");
        assert_eq!(
            seen.borrow().as_slice(),
            &[apps.join(".v2lite.app.new")],
            "校验的应是复制后的新包"
        );
        assert_eq!(fake_app_version(&bundle), "old-content", "原包绝不能被挪动");
        let left: Vec<_> = fs::read_dir(&apps)
            .unwrap_or_else(|e| panic!("读目录失败: {e}"))
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()
            .unwrap_or_else(|e| panic!("读目录失败: {e}"));
        assert_eq!(
            left,
            vec![std::ffi::OsString::from("v2lite.app")],
            "不该留下 .new/.old 残留"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_restore_old_bundle_when_new_rename_fails() {
        let dir = scratch("rollback-restore");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&bundle, "old-content");
        fake_app(&staged, "new-content");
        let res = install_checked(
            &staged,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| {
                if from.file_name().is_some_and(|n| n == ".v2lite.app.new") {
                    return Err(std::io::Error::other("injected new rename failure"));
                }
                fs::rename(from, to)
            },
        );
        assert!(res.is_err(), "新包改名失败应返回错误");
        assert_eq!(
            fake_app_version(&bundle),
            "old-content",
            "旧包应被完整改回原位"
        );
        let mut left: Vec<_> = fs::read_dir(&apps)
            .unwrap_or_else(|e| panic!("读目录失败: {e}"))
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()
            .unwrap_or_else(|e| panic!("读目录失败: {e}"));
        left.sort();
        assert_eq!(
            left,
            vec![std::ffi::OsString::from("v2lite.app")],
            "恢复成功后不该留下 .old/.new"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_keep_the_only_backup_when_restore_also_fails() {
        let dir = scratch("rollback-preserve-backup");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let staged = dir.join("cache").join("v2lite.app");
        let old = apps.join(".v2lite.app.old");
        fake_app(&bundle, "old-content");
        fake_app(&staged, "new-content");
        let res = install_checked(
            &staged,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| {
                let name = from
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                if name == ".v2lite.app.new" || name == ".v2lite.app.old" {
                    return Err(std::io::Error::other("injected rename failure"));
                }
                fs::rename(from, to)
            },
        );
        assert!(res.is_err(), "两次改名都失败应报错");
        assert!(!bundle.exists(), "本测试场景原包已移到 .old");
        assert_eq!(
            fake_app_version(&old),
            "old-content",
            "恢复失败时 .old 是唯一备份，绝不能被删除或改动"
        );
        assert!(
            apps.join(".v2lite.app.new").exists(),
            "备份未恢复时也不删新副本"
        );
        match res {
            Err(err) => assert!(err.contains(".v2lite.app.old"), "报错应告知备份路径: {err}"),
            Ok(()) => panic!("应当报错"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_recover_leftover_backup_on_cross_run_retry() {
        let dir = scratch("retry-recover");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let old = apps.join(".v2lite.app.old");
        let staged1 = dir.join("cache1").join("v2lite.app");
        fake_app(&bundle, "only-old-copy");
        fake_app(&staged1, "first-attempt");

        // 第一次换包：原包被移到 .old 后，新旧两次改名都失败，留下 .old 唯一备份。
        let first = install_checked(
            &staged1,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| {
                let name = from
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                if name == ".v2lite.app.new" || name == ".v2lite.app.old" {
                    return Err(std::io::Error::other("disk error"));
                }
                fs::rename(from, to)
            },
        );
        assert!(first.is_err());
        assert!(!bundle.exists(), "第一次失败后原包在 .old 里");
        assert_eq!(fake_app_version(&old), "only-old-copy");

        // 跨次重试（真实 fs::rename）：应先把 .old 还原回原名，再正常完成换包。
        let staged2 = dir.join("cache2").join("v2lite.app");
        fake_app(&staged2, "second-attempt");
        let second = install_checked(
            &staged2,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| fs::rename(from, to),
        );
        assert_eq!(second, Ok(()), "先安全还原旧备份后应能正常完成换包");
        assert_eq!(fake_app_version(&bundle), "second-attempt");
        assert!(!old.exists(), "换包成功后旧备份已清理");
        assert!(!apps.join(".v2lite.app.new").exists(), "不该留下 .new");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_refuse_retry_and_keep_backup_when_restore_still_fails() {
        let dir = scratch("retry-refuse");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let old = apps.join(".v2lite.app.old");
        fs::create_dir_all(&apps).unwrap_or_else(|e| panic!("建目录失败: {e}"));
        fake_app(&old, "only-old-copy");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&staged, "new-copy");

        // 重试时 .old 改名仍然失败：必须拒绝换包，唯一备份一个字节都不动。
        let res = install_checked(
            &staged,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| {
                if from.file_name().is_some_and(|n| n == ".v2lite.app.old") {
                    return Err(std::io::Error::other("persistent disk error"));
                }
                fs::rename(from, to)
            },
        );
        assert!(res.is_err(), "备份无法恢复时必须拒绝安装");
        assert!(!bundle.exists(), "拒绝安装时不能凭空生成半成品");
        assert_eq!(
            fake_app_version(&old),
            "only-old-copy",
            "唯一备份必须原封不动保留"
        );
        assert_eq!(fake_app_version(&staged), "new-copy");
        assert!(
            !apps.join(".v2lite.app.new").exists(),
            "拒绝安装不留新包副本"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn install_should_refuse_and_keep_both_when_backup_and_bundle_both_exist() {
        let dir = scratch("retry-both");
        let apps = dir.join("apps");
        let bundle = apps.join("v2lite.app");
        let old = apps.join(".v2lite.app.old");
        fake_app(&bundle, "current-app");
        fake_app(&old, "leftover-backup");
        let staged = dir.join("cache").join("v2lite.app");
        fake_app(&staged, "new-copy");

        let res = install_checked(
            &staged,
            &bundle,
            |_| Ok(()),
            |from: &Path, to: &Path| fs::rename(from, to),
        );
        assert!(res.is_err(), "原包与遗留备份并存时应拒绝换包");
        assert_eq!(fake_app_version(&bundle), "current-app");
        assert_eq!(fake_app_version(&old), "leftover-backup");
        let _ = fs::remove_dir_all(&dir);
    }
}
