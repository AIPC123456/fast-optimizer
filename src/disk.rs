//! 磁盘分区：查询用 PowerShell CIM，操作走 Storage cmdlet（等价系统磁盘管理），不内嵌第三方分区工具。

use crate::reg;
use serde_json::Value;

#[derive(Clone, Debug)]
pub struct DiskRow {
    pub disk: i32,
    pub part: i32,
    pub letter: String,
    pub kind: String,
    pub fs: String,
    pub label: String,
    pub size: u64,
    pub free: u64,
}

/// 物理磁盘总容量 / 已分配 / 未分配空闲空间。
#[derive(Clone, Debug)]
pub struct DiskFree {
    pub disk: i32,
    pub total: u64,
    pub allocated: u64,
    pub free: u64,
}

/// 磁盘布局诊断：区分卷内剩余、未分配空间、分区类型和可压缩空间。
#[derive(Clone, Debug)]
pub struct DiskLayout {
    pub disk: i32,
    pub total: u64,
    pub allocated: u64,
    pub unallocated: u64,
    pub partition_style: String,
    pub partitions: Vec<DiskRow>,
    pub diagnostics: Vec<String>,
}

pub fn disk_layout() -> Vec<DiskLayout> {
    let disks = list_disks();
    let script = r#"
Get-Disk | Select-Object Number,PartitionStyle,Size,AllocatedSize | ConvertTo-Json -Depth 3 -Compress"#;
    let raw = ps_run(script);
    let v: Value = serde_json::from_str(raw.trim()).unwrap_or(Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| if v.is_null() { vec![] } else { vec![v] });
    let mut out = Vec::new();
    for e in arr {
        if e.is_null() { continue; }
        let disk = e["Number"].as_i64().unwrap_or(0) as i32;
        let total = e["Size"].as_u64().unwrap_or(0);
        let allocated = e["AllocatedSize"].as_u64().unwrap_or(0);
        let unallocated = total.saturating_sub(allocated);
        let style = e["PartitionStyle"].as_str().unwrap_or("未知").to_string();
        let parts: Vec<DiskRow> = disks.iter().filter(|p| p.disk == disk).cloned().collect();
        let mut diag = Vec::new();
        if unallocated < 1024 * 1024 * 1024 {
            diag.push("磁盘末尾没有足够的未分配空间；卷内剩余空间不能直接新建分区。".into());
            let movable: Vec<&DiskRow> = parts.iter().filter(|p| !p.letter.is_empty() && p.free > 1024 * 1024 * 1024).collect();
            if !movable.is_empty() {
                diag.push("可先压缩有剩余空间的卷；若压缩空间被恢复/EFI/其他分区挡住，需要移动分区或使用磁盘管理工具。".into());
            }
        }
        if style.eq_ignore_ascii_case("MBR") && parts.iter().filter(|p| p.kind.contains("Primary") || p.kind.contains("主")).count() >= 4 {
            diag.push("MBR 主分区数量可能已达上限，继续新建主分区会失败；可考虑转换为 GPT 或使用扩展分区。".into());
        }
        if parts.iter().any(|p| p.kind.contains("Recovery") || p.kind.contains("恢复")) {
            diag.push("检测到恢复分区，压缩后未分配空间可能不在目标卷后方。".into());
        }
        out.push(DiskLayout { disk, total, allocated, unallocated, partition_style: style, partitions: parts, diagnostics: diag });
    }
    out.sort_by(|a,b| a.disk.cmp(&b.disk));
    out
}

/// 各物理磁盘的未分配空闲空间（不是卷内剩余）。
pub fn list_disks_free() -> Vec<DiskFree> {
    let script = r#"
Get-Disk | Select-Object Number,Size,AllocatedSize | ConvertTo-Json -Depth 3 -Compress"#;
    let raw = ps_run(script);
    let raw = raw.trim();
    let v: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| vec![v]);
    let mut out = Vec::new();
    for e in arr {
        if e.is_null() {
            continue;
        }
        let total = e["Size"].as_u64().unwrap_or(0);
        let allocated = e["AllocatedSize"].as_u64().unwrap_or(0);
        out.push(DiskFree {
            disk: e["Number"].as_i64().unwrap_or(0) as i32,
            total,
            allocated,
            free: total.saturating_sub(allocated),
        });
    }
    out.sort_by(|a, b| a.disk.cmp(&b.disk));
    out
}

/// 从命令输出提取含错误说明的行。
fn last_err(out: &str) -> String {
    let lines: Vec<&str> = out.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if let Some(e) = lines.iter().find(|l| {
        let lo = l.to_lowercase();
        lo.contains("error") || lo.contains("错误") || lo.contains("空间")
            || lo.contains("拒绝") || lo.contains("denied") || lo.contains("not enough")
    }) {
        return e.to_string();
    }
    lines.last().map(|s| s.to_string()).unwrap_or_else(|| "未知错误".to_string())
}

fn ps_run(script: &str) -> String {
    reg::run_cmd(
        "powershell",
        &["-NoProfile", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {script}")],
    )
}

pub fn list_disks() -> Vec<DiskRow> {
    let script = r#"
Get-Partition | ForEach-Object {
  $p = $_
  $v = Get-Volume -Partition $p -ErrorAction SilentlyContinue
  [pscustomobject]@{
    Disk=$p.DiskNumber; Part=$p.PartitionNumber;
    Letter= if ($p.DriveLetter -eq [char]0 -or $null -eq $p.DriveLetter) { '' } else { [string]$p.DriveLetter };
    Type=[string]$p.Type;
    Fs= if ($v) { [string]$v.FileSystem } else { '' };
    Label= if ($v) { [string]$v.FileSystemLabel } else { '' };
    Size=[long]$p.Size;
    Free= if ($v -and $v.SizeRemaining) { [long]$v.SizeRemaining } else { 0 }
  }
} | ConvertTo-Json -Depth 3 -Compress"#;
    let raw = ps_run(script);
    let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| vec![v]);
    let mut out = Vec::new();
    for e in arr {
        if e.is_null() {
            continue;
        }
        out.push(DiskRow {
            disk: e["Disk"].as_i64().unwrap_or(0) as i32,
            part: e["Part"].as_i64().unwrap_or(0) as i32,
            letter: e["Letter"].as_str().unwrap_or_default().into(),
            kind: e["Type"].as_str().unwrap_or_default().into(),
            fs: e["Fs"].as_str().unwrap_or_default().into(),
            label: e["Label"].as_str().unwrap_or_default().into(),
            size: e["Size"].as_u64().unwrap_or(0),
            free: e["Free"].as_u64().unwrap_or(0),
        });
    }
    out.sort_by(|a, b| a.disk.cmp(&b.disk).then(a.part.cmp(&b.part)));
    out
}

fn ok(msg: &str) -> bool {
    msg.contains("OK") || msg.to_lowercase().contains("successful") || msg.trim().is_empty()
}

/// 扩容到该分区可支持的最大大小。
pub fn resize_max(letter: &str) -> String {
    let r = ps_run(&format!(
        "Resize-Partition -DriveLetter '{letter}' -Size (Get-PartitionSupportedSize -DriveLetter '{letter}').SizeMax -ErrorAction Stop; 'OK'"
    ));
    if ok(&r) {
        format!("✅ 分区 {letter}: 已扩容到最大")
    } else {
        format!("❌ 扩容失败：{}", r.lines().next().unwrap_or("未知错误").trim())
    }
}

/// 把分区调整到指定 MB（小于当前=缩小压缩，大于=扩大）。
pub fn resize_to(letter: &str, size_mb: u64) -> String {
    if size_mb == 0 {
        return "❌ 请输入目标分区大小（MB）".to_string();
    }
    let r = ps_run(&format!(
        "Resize-Partition -DriveLetter '{letter}' -Size ({}MB) -ErrorAction Stop; 'OK'",
        size_mb
    ));
    if ok(&r) {
        format!("✅ 分区 {letter}: 已调整为 {size_mb} MB")
    } else {
        format!("❌ 调整失败：{}", last_err(&r))
    }
}

/// 格式化分区（高危：会清空数据）。
pub fn format_volume(letter: &str, fs: &str, label: &str) -> String {
    let esc = label.replace('\'', "''");
    let r = ps_run(&format!(
        "Format-Volume -DriveLetter '{letter}' -FileSystem {fs} -NewFileSystemLabel '{esc}' -Confirm:$false -ErrorAction Stop; 'OK'"
    ));
    if ok(&r) {
        format!("✅ 分区 {letter}: 已格式化为 {fs}")
    } else {
        format!("❌ 格式化失败：{}", r.lines().next().unwrap_or("未知错误").trim())
    }
}

/// 在指定磁盘上新建分区；size_mb=0 表示占满剩余空间。
pub fn create_partition(disk: i32, size_mb: u64, letter: &str, fs: &str, label: &str) -> String {
    let size = if size_mb > 0 {
        format!("-Size ({}MB)", size_mb)
    } else {
        "-UseMaximumSize".to_string()
    };
    let letter_arg = if letter.is_empty() {
        "-AssignDriveLetter".to_string()
    } else {
        format!("-DriveLetter '{letter}'")
    };
    let esc = label.replace('\'', "''");
    let script = format!(
        "$p = New-Partition -DiskNumber {disk} {size} {letter_arg} -ErrorAction Stop\n\
         if ($p) {{ Format-Volume -Partition $p -FileSystem {fs} -NewFileSystemLabel '{esc}' -Confirm:$false | Out-Null }}\n'OK'"
    );
    let r = ps_run(&script);
    if ok(&r) {
        format!("✅ 已在磁盘 {disk} 新建分区（{fs}）")
    } else {
        format!("❌ 新建分区失败：{}", last_err(&r))
    }
}

/// 删除分区（高危：会清空数据）。
pub fn delete_partition(disk: i32, part: i32) -> String {
    let r = ps_run(&format!(
        "Remove-Partition -DiskNumber {disk} -PartitionNumber {part} -Confirm:$false -ErrorAction Stop; 'OK'"
    ));
    if ok(&r) {
        format!("✅ 已删除磁盘 {disk} 分区 {part}")
    } else {
        format!("❌ 删除失败：{}", r.lines().next().unwrap_or("未知错误").trim())
    }
}

/// 修改分区盘符。
pub fn change_letter(old: &str, new: &str) -> String {
    let r = ps_run(&format!("Set-Partition -DriveLetter '{old}' -NewDriveLetter '{new}' -ErrorAction Stop; 'OK'"));
    if ok(&r) {
        format!("✅ 盘符 {old}: → {new}:")
    } else {
        format!("❌ 改盘符失败：{}", r.lines().next().unwrap_or("未知错误").trim())
    }
}
