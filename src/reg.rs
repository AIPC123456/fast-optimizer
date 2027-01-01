//! Windows 注册表与外部命令辅助。

use std::ffi::OsStr;
use std::process::Command;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hive {
    Hkcu,
    Hklm,
}

impl Hive {
    fn root(self) -> RegKey {
        match self {
            Hive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
            Hive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
        }
    }
}

fn open(hive: Hive, path: &str, write: bool) -> Option<RegKey> {
    let flags = if write { KEY_READ | KEY_WRITE } else { KEY_READ };
    hive.root()
        .open_subkey_with_flags(path, flags)
        .ok()
}

fn open_create(hive: Hive, path: &str) -> Option<RegKey> {
    hive.root().create_subkey(path).ok().map(|(k, _disp)| k)
}

pub fn set_dword(hive: Hive, path: &str, name: &str, val: u32) -> bool {
    match open_create(hive, path) {
        Some(k) => k.set_value(name, &val).is_ok(),
        None => false,
    }
}

pub fn set_string(hive: Hive, path: &str, name: &str, val: &str) -> bool {
    match open_create(hive, path) {
        Some(k) => k.set_value(name, &val.to_string()).is_ok(),
        None => false,
    }
}

pub fn get_dword(hive: Hive, path: &str, name: &str) -> Option<u32> {
    let k = open(hive, path, false)?;
    k.get_value::<u32, _>(name).ok()
}

pub fn get_string(hive: Hive, path: &str, name: &str) -> Option<String> {
    let k = open(hive, path, false)?;
    k.get_value::<String, _>(name).ok()
}

/// 只读打开注册表键，返回原始 RegKey（供枚举子键/值）。
pub fn open_read(hive: Hive, path: &str) -> Option<RegKey> {
    open(hive, path, false)
}

pub fn enum_values(hive: Hive, path: &str) -> Vec<(String, String)> {
    let Some(k) = open(hive, path, false) else { return Vec::new() };
    let mut out = Vec::new();
    for (name, _raw) in k.enum_values().flatten() {
        let cmd: String = k.get_value::<String, _>(&name).unwrap_or_default();
        out.push((name, cmd));
    }
    out
}

pub fn value_exists(hive: Hive, path: &str, name: &str) -> bool {
    open(hive, path, false).map(|k| k.get_value::<u32, _>(name).is_ok() || k.get_value::<String, _>(name).is_ok()).unwrap_or(false)
}

pub fn delete_value(hive: Hive, path: &str, name: &str) -> bool {
    match open(hive, path, true) {
        Some(k) => k.delete_value(name).is_ok(),
        None => false,
    }
}

pub fn delete_key_tree(hive: Hive, path: &str) -> bool {
    hive.root().delete_subkey_all(path).is_ok()
}

/// 兼容 REG_SZ / REG_DWORD 读取，把值归一成字符串；都读不到返回 None。
pub fn get_string_or_dword(hive: Hive, path: &str, name: &str) -> Option<String> {
    if let Some(v) = get_dword(hive, path, name) {
        return Some(v.to_string());
    }
    get_string(hive, path, name)
}

/// 判断注册表子键是否存在（含默认键）。
pub fn key_exists(hive: Hive, path: &str) -> bool {
    hive.root().open_subkey(path).is_ok()
}

/// 解码命令输出：先按 UTF-8 严格解码，失败则按中文系统 GBK(936) 解码。
fn decode_output(raw: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    let (cow, _, _) = encoding_rs::GBK.decode(raw);
    cow.into_owned()
}

/// 同步执行外部命令，返回合并后的输出文本；不弹窗。
pub fn run_cmd(exe: &str, args: &[&str]) -> String {
    run_cmd_code(exe, args).1
}

/// 同步执行外部命令，返回 (退出码, 合并输出)；不弹窗。成败以退出码为准，输出文本仅作展示。
pub fn run_cmd_code(exe: &str, args: &[&str]) -> (i32, String) {
    match Command::new(exe)
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
    {
        Ok(o) => {
            let mut s = decode_output(&o.stdout);
            let err = decode_output(&o.stderr);
            if !err.is_empty() {
                s.push_str(&err);
            }
            (o.status.code().unwrap_or(-1), s.trim().to_string())
        }
        Err(e) => (-1, format!("ERR {e}")),
    }
}

/// 用默认浏览器/关联程序打开 URL。
pub fn open_url(url: &str) {
    let _ = Command::new("cmd")
        .args(["/c", "start", "", url])
        .creation_flags(0x0800_0000)
        .spawn();
}

/// 启动一个外部程序（独立进程，不阻塞界面）。
pub fn spawn(exe: &str, args: &[&str]) {
    let _ = Command::new(exe)
        .args(args)
        .creation_flags(0x0800_0000)
        .spawn();
}

/// 在资源管理器中定位并选中指定文件。
pub fn open_containing_dir(path: &str) {
    let _ = Command::new("explorer.exe")
        .arg(format!("/select,\"{}\"", path))
        .spawn();
}

/// 在资源管理器中打开指定目录。
pub fn open_dir(dir: &str) {
    let _ = Command::new("explorer.exe")
        .arg(dir)
        .spawn();
}

pub fn os_str(s: &str) -> &OsStr {
    OsStr::new(s)
}

// 登记文件/目录到重启后删除（占用中删不掉时兜底），对应 Win32 MoveFileEx。
#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(existing: *const u16, new_name: *const u16, flags: u32) -> i32;
}

#[cfg(windows)]
const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 0x4;

/// 把路径登记为下次重启后删除；成功返回 true。
pub fn move_file_reboot(path: &str) -> bool {
    #[cfg(windows)]
    {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0 }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}
