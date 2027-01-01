fn main() {
    // 把程序图标与版本信息写入 PE 资源，使资源管理器/任务栏显示自定义图标与版本号。
    // 资源编译失败必须显式报错，不能吞掉，否则版本段/图标会静默丢失。
    embed_resource::compile("app.rc", embed_resource::NONE)
        .manifest_required()
        .expect("编译 app.rc 资源（图标/版本信息）失败");
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
}
