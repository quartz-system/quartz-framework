//! Small release snapshot. Only entries pinned by the installed framework can run.
use std::{
    env, fs, io,
    path::Path,
    process::{Command, ExitCode},
};

fn check(command: &mut Command) -> io::Result<()> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other("command failed"))
    }
}

fn fetch(base: &str, name: &str, digest: &str, path: &Path) -> io::Result<()> {
    check(
        Command::new("curl")
            .args([
                "-q",
                "-fS",
                "--progress-bar",
                "--proto",
                "=https",
                "--max-filesize",
                "4294967296",
                "-o",
            ])
            .arg(path)
            .arg(format!("{base}/{name}")),
    )?;
    let hash = Command::new("sha256sum").arg(path).output()?;
    if !hash.status.success() || hash.stdout.get(..64) != Some(digest.as_bytes()) {
        return Err(io::Error::other("release checksum mismatch"));
    }
    Ok(())
}

fn main() -> io::Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    let home = env::home_dir().ok_or(io::Error::other("Missing home"))?;
    let lib = home.join(".local/lib/quartz");
    let apps = home.join("Applications");
    if let [op, input, rest @ ..] = args.as_slice()
        && (op == "run" || (op == "install" && rest.is_empty()))
    {
        let local = op == "run" && input.ends_with(".gem");
        let name = if local {
            Path::new(input)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
        } else {
            input
        };
        let [id, filename, digest, helper] = include_str!("catalog")
            .lines()
            .map(|s| s.split_whitespace().collect::<Vec<_>>())
            .find(|fields| fields.get(usize::from(local)) == Some(&name))
            .and_then(|fields| <[&str; 4]>::try_from(fields).ok())
            .ok_or(io::Error::other("unknown application"))?;
        let file = if local {
            Path::new(input).canonicalize()?
        } else {
            apps.join(filename)
        };
        let base = env::var("QUARTZ_DEPOT")
            .unwrap_or_else(|_| "https://store.quartz-os.org/linux-preview-1".into());
        let launcher = lib.join(id);
        if op == "run" && !file.is_file() {
            return Err(io::Error::other("missing gem"));
        }
        if !launcher.try_exists()? {
            let temp = lib.join(format!(".launcher-{}", std::process::id()));
            fs::create_dir(&temp)?;
            let result = (|| {
                let archive = temp.join("launcher.tar");
                fetch(&base, &format!("{id}-launcher.tar"), helper, &archive)?;
                check(
                    Command::new("tar")
                        .arg("--no-same-owner")
                        .arg("-xf")
                        .arg(&archive)
                        .arg("-C")
                        .arg(&temp),
                )?;
                fs::remove_file(archive)?;
                fs::rename(&temp, &launcher)
            })();
            if result.is_err() {
                let _ = fs::remove_dir_all(temp);
            }
            result?;
        }
        if op == "run" {
            check(
                Command::new(launcher.join("run-linux.sh"))
                    .args(rest)
                    .arg(file),
            )?;
        } else {
            fs::create_dir_all(&apps)?;
            if file.try_exists()? {
                return Err(io::Error::other("already installed"));
            }
            let stage = apps.join(format!(".gem-{}", std::process::id()));
            fs::create_dir(&stage)?;
            let game = stage.join("app");
            let result =
                fetch(&base, filename, digest, &game).and_then(|_| fs::hard_link(game, &file));
            let _ = fs::remove_dir_all(stage);
            result?;
            println!("Installed {}. Run gem run {id}", file.display());
        }
        return Ok(ExitCode::SUCCESS);
    }
    if args.is_empty() {
        return Err(io::Error::other(
            "Usage: gem install NAME | gem run NAME | gem list ROOT",
        ));
    }
    check(Command::new(lib.join("runner")).arg("gem").args(args))?;
    Ok(ExitCode::SUCCESS)
}
