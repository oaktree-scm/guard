use std::path::PathBuf;

use oaktree_guard::find_root;

use crate::folder::Folder;

fn root_from(folder: &Folder, start: &str) -> PathBuf {
    let start = folder.path().join(start);
    std::fs::create_dir_all(&start).expect("the folder is made");
    let root = find_root(&start).expect("the root is found");
    root.strip_prefix(folder.path()).expect("the root is inside the test folder").to_path_buf()
}

#[test]
fn the_root_of_a_repository_is_found_from_any_crate() {
    let folder = Folder::with(&[("r/.git/HEAD", ""), ("r/Cargo.lock", ""), ("r/fuzz/Cargo.lock", "")]);
    assert_eq!(root_from(&folder, "r/crates/a"), PathBuf::from("r"));
    assert_eq!(root_from(&folder, "r/fuzz/a"), PathBuf::from("r"));
    assert_eq!(root_from(&folder, "r"), PathBuf::from("r"));
}

#[test]
fn a_repository_inside_another_is_its_own_root() {
    let folder = Folder::with(&[
        ("workshop/.git/HEAD", ""),
        ("workshop/Cargo.lock", ""),
        ("workshop/repos/cloned/.git/HEAD", ""),
        ("workshop/repos/linked/.git", "gitdir: ../../.git/modules/linked\n"),
    ]);
    for name in ["cloned", "linked"] {
        let root = PathBuf::from("workshop/repos").join(name);
        assert_eq!(root_from(&folder, &format!("workshop/repos/{name}/crates/a")), root);
    }
}

#[test]
fn what_cargo_fetched_never_reaches_past_its_own_folder() {
    let folder = Folder::with(&[
        ("home/Cargo.lock", ""),
        ("home/.cargo/git/checkouts/guard-0123/abc/.cargo-ok", ""),
        ("home/.cargo/git/checkouts/other-0123/abc/.git/HEAD", ""),
    ]);
    for name in ["guard-0123", "other-0123"] {
        let root = PathBuf::from("home/.cargo/git/checkouts").join(name).join("abc");
        let start = root.join("crates/a");
        assert_eq!(root_from(&folder, &start.to_string_lossy()), root);
    }
}

#[test]
fn a_plain_copy_of_the_files_uses_the_topmost_lock_file() {
    let folder = Folder::with(&[("copy/Cargo.lock", ""), ("copy/fuzz/Cargo.lock", "")]);
    assert_eq!(root_from(&folder, "copy/fuzz/a"), PathBuf::from("copy"));
    assert_eq!(root_from(&folder, "bare/a"), PathBuf::from("bare/a"));
}

#[test]
fn other_repositories_and_build_folders_are_left_out() {
    let folder = Folder::with(&[
        (".git/a.py", ""),
        (".oak/a.py", ""),
        ("Cargo.toml", ""),
        ("target/a.py", ""),
        ("fuzz/target/CACHEDIR.TAG", ""),
        ("fuzz/target/a.py", ""),
        ("repos/cloned/.git/HEAD", ""),
        ("repos/cloned/a.py", ""),
        ("repos/linked/.git", ""),
        ("repos/linked/a.py", ""),
    ]);
    assert_eq!(folder.violations(), []);
    folder.write("src/target/a.py", "");
    assert_eq!(folder.violations().len(), 1);
}

#[test]
fn folders_are_watched_whole_unless_something_in_them_is_left_out() {
    let folder = Folder::with(&[
        (".git/HEAD", ""),
        ("Cargo.toml", ""),
        ("target/a", ""),
        ("crates/a/src/lib.rs", ""),
        ("crates/a/Cargo.toml", ""),
        ("fuzz/Cargo.toml", ""),
        ("fuzz/src/main.rs", ""),
        ("fuzz/target/a", ""),
    ]);
    let watched = oaktree_guard::check(folder.path()).expect("the folder is read").watched;
    let expected = ["Cargo.toml", "crates", "fuzz/Cargo.toml", "fuzz/src"];
    assert_eq!(watched, expected.map(|name| folder.path().join(name)));
}
