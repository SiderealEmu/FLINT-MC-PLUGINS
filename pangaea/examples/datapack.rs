//! Writes the plugin's files as JSON into a folder, one file each, for a look at them:
//! `cargo run -p pangaea --example datapack -- <folder> [config.toml]`. Files that are merged
//! into vanilla's end in `.merge.json`.

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("a folder to write to"));
    let text = args.next().map(|f| std::fs::read_to_string(f).expect("the config file")).unwrap_or_default();
    let (config, problems) = pangaea::config::Config::parse(&text);
    problems.iter().for_each(|p| eprintln!("{p}"));
    for f in pangaea::terrain::files(&config) {
        let path = dir.join(if f.merge { f.path.replace(".json", ".merge.json") } else { f.path });
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_string_pretty(&f.json).unwrap()).unwrap();
    }
}
