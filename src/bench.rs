//! 本地轻量跑分：CPU 整数运算 / 内存拷贝 / 磁盘顺序读写，给一个可前后对比的相对分。
//! 纯本地计算，不依赖联网基准库；同一台机器加内存、换固态、关后台都能看出差距。

use std::io::{Read, Write};
use std::time::{Instant, SystemTime};

pub struct BenchResult {
    pub cpu_mops: f64,
    pub mem_mbps: f64,
    pub disk_write: f64,
    pub disk_read: f64,
    pub cpu_score: i32,
    pub mem_score: i32,
    pub disk_score: i32,
    pub total: i32,
    pub level: String,
    pub detail: String,
}

fn uid() -> String {
    let n = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", n, std::process::id())
}

pub fn run() -> BenchResult {
    // ---- CPU：8 亿次乘加（约 0.5 秒采样，避免太快读出抖动）----
    const CPU_ITER: u64 = 800_000_000;
    let mut acc: u64 = 1;
    let sw = Instant::now();
    for i in 0..CPU_ITER {
        acc = acc.wrapping_mul(31).wrapping_add(i);
    }
    let cpu_sec = sw.elapsed().as_secs_f64().max(0.001);
    let cpu_mops = (CPU_ITER as f64 / cpu_sec / 1_000_000.0 * 10.0).round() / 10.0;
    std::hint::black_box(acc);

    // ---- 内存：32MB × 40 次块拷贝 ----
    const BLOCK: usize = 32 * 1024 * 1024;
    const TIMES: usize = 40;
    let mut src = vec![0u8; BLOCK];
    let mut dst = vec![0u8; BLOCK];
    for i in (0..BLOCK).step_by(4096) {
        src[i] = i as u8;
    }
    let sw = Instant::now();
    for _ in 0..TIMES {
        dst.copy_from_slice(&src);
    }
    let mem_sec = sw.elapsed().as_secs_f64().max(0.001);
    let mem_mbps = (BLOCK as f64 * TIMES as f64 / 1024.0 / 1024.0 / mem_sec).round();

    // ---- 磁盘：128MB 顺序写 + 读 ----
    const CHUNK: usize = 1024 * 1024;
    const CHUNKS: usize = 128;
    let buf: Vec<u8> = (0..CHUNK).map(|i| (i % 256) as u8).collect();
    let tmp = std::env::temp_dir().join(format!("fo_bench_{}.tmp", uid()));
    let mut disk_write = 0.0;
    let mut disk_read = 0.0;
    let mut disk_ok = true;

    if let Ok(mut fs) = std::fs::File::create(&tmp) {
        let sw = Instant::now();
        for _ in 0..CHUNKS {
            let _ = fs.write_all(&buf);
        }
        let _ = fs.sync_all();
        disk_write = (CHUNKS as f64 / sw.elapsed().as_secs_f64().max(0.001)).round();
        drop(fs);
        if let Ok(mut fs) = std::fs::File::open(&tmp) {
            let mut read: u64 = 0;
            let mut chunk = vec![0u8; CHUNK];
            let sw = Instant::now();
            loop {
                let n = fs.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                read += n as u64;
            }
            disk_read = (read as f64 / 1024.0 / 1024.0 / sw.elapsed().as_secs_f64().max(0.001)).round();
        }
    } else {
        disk_ok = false;
    }
    let _ = std::fs::remove_file(&tmp);

    // ---- 相对分：三段各按 2026 主流轻薄本（Ultra5 / 32G LPDDR5 / NVMe）约 1000 分标定 ----
    let cpu_score = (cpu_mops / 1.47).round() as i32;
    let mem_score = (mem_mbps / 13.1).round() as i32;
    let disk_score = ((disk_write + disk_read) / 7.2).round() as i32;
    let total = cpu_score + mem_score + disk_score;
    let level = if total >= 2800 {
        "旗舰"
    } else if total >= 2200 {
        "高性能"
    } else if total >= 1500 {
        "主流"
    } else if total >= 900 {
        "够用"
    } else {
        "偏低（建议查后台与硬盘健康）"
    };

    let mut detail = String::new();
    detail.push_str(&format!("CPU 整数运算：{cpu_mops} 百万次/秒（8 亿次耗时 {cpu_sec:.2} 秒）\n"));
    detail.push_str(&format!("内存拷贝：{mem_mbps:.0} MB/s（32MB × {TIMES} 次，耗时 {mem_sec:.2} 秒）\n"));
    if disk_ok {
        detail.push_str(&format!(
            "磁盘顺序写：{disk_write:.0} MB/s    顺序读：{disk_read:.0} MB/s（128MB 测试文件）\n"
        ));
    } else {
        detail.push_str("磁盘测试失败（临时目录不可写）\n");
    }
    detail.push_str(&format!("分段得分：CPU {cpu_score} · 内存 {mem_score} · 磁盘 {disk_score}\n"));
    detail.push_str(&format!("综合得分：{total}（{level}）  —— 本软件自定义相对分，只用于同一台机器优化前后对比"));

    BenchResult {
        cpu_mops,
        mem_mbps,
        disk_write,
        disk_read,
        cpu_score,
        mem_score,
        disk_score,
        total,
        level: level.to_string(),
        detail,
    }
}
