fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // ビルドを行うホストではなく出力先の OS で判定し、Windows 向けの場合だけアイコンを埋め込む。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // エクスプローラーやショートカットでも同じアイコンを使えるよう、実行ファイルに埋め込む。
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("failed to embed the application icon");
    }
}
