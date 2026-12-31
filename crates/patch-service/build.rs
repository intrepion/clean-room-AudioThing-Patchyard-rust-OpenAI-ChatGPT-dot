fn main() {
    println!("cargo:rerun-if-changed=proto/patch.pb");
    println!("cargo:rerun-if-changed=proto/patch.proto");
    connectrpc_build::Config::new()
        .files(&["patch.proto"])
        .includes(&["proto"])
        .descriptor_set("proto/patch.pb")
        .include_file("_connectrpc.rs")
        .compile()
        .expect("checked-in patch schema descriptor");
}
