//! 后台异步只读枚举缓存：把 PowerShell / WMI / CIM 等重型枚举移出 egui 帧回调，
//! 主线程只渲染缓存，线程完成后回写并请求重绘，避免切页卡顿冻结。

use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use egui::Context;

pub struct Async<T: Clone + Send + 'static> {
    data: Arc<Mutex<Option<T>>>,
    started: AtomicBool,
}

impl<T: Clone + Send + 'static> Default for Async<T> {
    fn default() -> Self {
        Self { data: Arc::new(Mutex::new(None)), started: AtomicBool::new(false) }
    }
}

impl<T: Clone + Send + 'static> Async<T> {
    /// 未启动则在后台线程跑 f；已启动/已有值直接返回缓存。线程完成后回写并请求重绘。
    pub fn load<F: FnOnce() -> T + Send + 'static>(&self, ctx: &Context, f: F) {
        if !self.started.swap(true, Ordering::SeqCst) {
            let data = self.data.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let v = f();
                if let Ok(mut g) = data.lock() {
                    *g = Some(v);
                }
                ctx.request_repaint();
            });
        }
    }

    /// 读取当前缓存；尚未完成时返回 None。
    pub fn get(&self) -> Option<T> {
        self.data.lock().ok().and_then(|g| g.clone())
    }

    /// 是否已触发后台加载。
    pub fn started(&self) -> bool {
        self.started.load(Ordering::SeqCst)
    }

    /// 清空缓存并允许重新后台加载（操作变更后刷新用）。
    pub fn reset(&self) {
        self.started.store(false, Ordering::SeqCst);
        if let Ok(mut g) = self.data.lock() {
            *g = None;
        }
    }
}
