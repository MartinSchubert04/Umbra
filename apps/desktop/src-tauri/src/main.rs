// Sin consola en release: vive en la bandeja (o en ningun lado, ver window.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `umbra.exe --channel`: el puente MCP por stdio que lanza Claude Code (ver
    // umbra-core/src/bridge.rs). No abre la app: le habla a la que ya esta corriendo.
    if std::env::args().nth(1).as_deref() == Some("--channel") {
        return umbra_core::bridge::run(&umbra_lib::data_dir());
    }
    umbra_lib::run()
}
