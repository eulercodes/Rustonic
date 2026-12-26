//! Path handling for project files: making audio paths relative to the project so that a
//! project folder can be moved, and resolving them again on load.

use std::path::{Component, Path, PathBuf};

/// Cleans up `.` and `..` by looking only at the text of the path. It does not touch the file
/// system, so it does not follow symbolic links.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                // Do not climb above a root or past the start of a relative path.
                let can_pop = matches!(out.components().next_back(), Some(Component::Normal(_)));
                if can_pop {
                    out.pop();
                } else if !out.has_root() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Makes `path` absolute, using the current directory for relative paths, and cleans it up.
pub fn absolutize(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return normalize(path);
    }
    match std::env::current_dir() {
        Ok(cwd) => normalize(&cwd.join(path)),
        Err(_) => normalize(path),
    }
}

/// How many leading components are a drive prefix or the root, such as `C:` and `\`, or `/`.
fn root_len(path: &Path) -> usize {
    path.components()
        .take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        .count()
}

/// Writes `target` relative to the folder `base`, for example `../audio/kick.wav`.
///
/// Returns `None` when a relative path would be a poor choice: either path is not absolute, they
/// are on different drives, or they share nothing but the root. Those stay absolute.
pub fn relative_to(base: &Path, target: &Path) -> Option<PathBuf> {
    if !base.is_absolute() || !target.is_absolute() {
        return None;
    }
    let base = normalize(base);
    let target = normalize(target);
    let b: Vec<_> = base.components().collect();
    let t: Vec<_> = target.components().collect();

    let common = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if common <= root_len(&base) {
        return None;
    }

    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for component in &t[common..] {
        out.push(component.as_os_str());
    }
    Some(out)
}

/// A path as it is written in a project file: relative paths use `/` on every system.
pub fn to_portable(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let joined = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    PathBuf::from(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[cfg(unix)]
    mod unix {
        use super::*;

        #[test]
        fn normalize_resolves_dots() {
            assert_eq!(normalize(&p("/a/b/../c/./d")), p("/a/c/d"));
            assert_eq!(normalize(&p("/../a")), p("/a"));
            assert_eq!(normalize(&p("a/../../b")), p("../b"));
        }

        #[test]
        fn files_inside_the_project_folder_become_short_relative_paths() {
            assert_eq!(
                relative_to(&p("/home/me/song"), &p("/home/me/song/audio/kick.wav")),
                Some(p("audio/kick.wav"))
            );
        }

        #[test]
        fn files_next_to_the_project_folder_climb_out_of_it() {
            assert_eq!(
                relative_to(&p("/home/me/song"), &p("/home/me/samples/kick.wav")),
                Some(p("../samples/kick.wav"))
            );
        }

        #[test]
        fn files_on_an_unrelated_tree_stay_absolute() {
            assert_eq!(
                relative_to(&p("/home/me/song"), &p("/mnt/audio/kick.wav")),
                None
            );
        }

        #[test]
        fn relative_inputs_are_not_converted() {
            assert_eq!(relative_to(&p("song"), &p("/home/me/kick.wav")), None);
            assert_eq!(relative_to(&p("/home/me"), &p("kick.wav")), None);
        }
    }

    #[test]
    fn portable_paths_use_forward_slashes() {
        let relative: PathBuf = ["..", "samples", "kick.wav"].iter().collect();
        assert_eq!(to_portable(&relative), p("../samples/kick.wav"));
    }

    #[test]
    fn absolutize_makes_paths_absolute_and_tidy() {
        let result = absolutize(&p("some/../file.wav"));
        assert!(result.is_absolute());
        assert!(result.ends_with("file.wav"));
        assert!(!result.components().any(|c| c == Component::ParentDir));
    }
}
