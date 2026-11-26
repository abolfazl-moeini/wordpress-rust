//! `WP_Filesystem_Direct` (pinned `wp-admin/includes/class-wp-filesystem-direct.php`) and the two
//! permission helpers of `WP_Filesystem_Base` it relies on (`gethchmod`, `getnumchmodfromh`).
//!
//! Owner and group names come from the platform's `stat` tool because the port has no `unsafe`
//! access to `getpwuid`; `chown`/`chgrp` call the platform tools for the same reason.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wprs_php::{Key, PhpArray, Value};

/// `FS_CHMOD_FILE` and `FS_CHMOD_DIR`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FsDirect {
    pub chmod_file: i64,
    pub chmod_dir: i64,
}

fn path_of(bytes: &[u8]) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::path::PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

fn b(v: &Value) -> Vec<u8> {
    v.to_string_bytes()
}

fn boolean(v: bool) -> Value {
    Value::Bool(v)
}

fn put(array: &mut PhpArray, key: &str, value: Value) {
    array.insert(Key::from_bytes(key.as_bytes().to_vec()), value);
}

fn text(s: &str) -> Value {
    Value::String(s.as_bytes().to_vec())
}

fn tool(args: &[&str]) -> Option<String> {
    let out = Command::new(args[0]).args(&args[1..]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

/// `stat` format of the owner (`u`) or group (`g`) name; `None` when the id has no name.
fn stat_name(path: &[u8], group: bool) -> Option<String> {
    let path = path_of(path);
    let path = path.to_string_lossy();
    let name = if cfg!(target_os = "macos") {
        tool(&["stat", "-f", if group { "%Sg" } else { "%Su" }, &path])
    } else {
        tool(&["stat", "-c", if group { "%G" } else { "%U" }, &path])
    }?;
    if name.is_empty() || name == "UNKNOWN" || name.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(name)
}

/// Seconds since the epoch of a system time.
fn secs(time: std::io::Result<SystemTime>) -> Option<i64> {
    let time = time.ok()?;
    Some(match time.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    })
}

/// `gmdate( 'M j', $t )` and `gmdate( 'h:i:s', $t )`.
fn gmdate_parts(t: i64) -> (String, String) {
    let days = t.div_euclid(86_400);
    let rem = t.rem_euclid(86_400);
    // Civil date from days since 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let _ = (era, yoe);
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let hour = rem / 3600;
    let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
    (
        format!("{} {}", months[(month - 1) as usize], day),
        format!("{:02}:{:02}:{:02}", h12, (rem / 60) % 60, rem % 60),
    )
}

fn access(path: &[u8], flag: &str) -> bool {
    let path = path_of(path);
    !path.as_os_str().is_empty()
        && Command::new("test")
            .arg(flag)
            .arg(&path)
            .status()
            .is_ok_and(|s| s.success())
}

fn basename(path: &[u8]) -> Vec<u8> {
    let trimmed = path.strip_suffix(b"/").unwrap_or(path);
    let trimmed = if trimmed.is_empty() && !path.is_empty() {
        b"/".as_slice()
    } else {
        trimmed
    };
    match trimmed.iter().rposition(|c| *c == b'/') {
        Some(at) if trimmed.len() > 1 => trimmed[at + 1..].to_vec(),
        _ => trimmed.to_vec(),
    }
}

fn dirname(path: &[u8]) -> Vec<u8> {
    let trimmed: &[u8] = {
        let mut end = path.len();
        while end > 1 && path[end - 1] == b'/' {
            end -= 1;
        }
        &path[..end]
    };
    match trimmed.iter().rposition(|c| *c == b'/') {
        Some(0) => b"/".to_vec(),
        Some(at) => {
            let mut end = at;
            while end > 1 && trimmed[end - 1] == b'/' {
                end -= 1;
            }
            trimmed[..end].to_vec()
        }
        None => b".".to_vec(),
    }
}

/// `WP_Filesystem_Base::gethchmod()` over an already read `getchmod()` octal string.
pub(crate) fn gethchmod_from(chmod_octal: &str) -> String {
    let perms = i64::from_str_radix(chmod_octal, 8).unwrap_or(0);
    let mut info = String::from(if perms & 0xC000 == 0xC000 {
        "s"
    } else if perms & 0xA000 == 0xA000 {
        "l"
    } else if perms & 0x8000 == 0x8000 {
        "-"
    } else if perms & 0x6000 == 0x6000 {
        "b"
    } else if perms & 0x4000 == 0x4000 {
        "d"
    } else if perms & 0x2000 == 0x2000 {
        "c"
    } else if perms & 0x1000 == 0x1000 {
        "p"
    } else {
        "u"
    });
    let bit = |mask: i64, yes: &'static str| if perms & mask != 0 { yes } else { "-" };
    let special = |exec: i64, set: i64, with: &str, without: &str, lone: &str| {
        if perms & exec != 0 {
            if perms & set != 0 { with } else { "x" }
        } else if perms & set != 0 {
            without
        } else {
            lone
        }
        .to_owned()
    };
    info.push_str(bit(0x0100, "r"));
    info.push_str(bit(0x0080, "w"));
    info.push_str(&special(0x0040, 0x0800, "s", "S", "-"));
    info.push_str(bit(0x0020, "r"));
    info.push_str(bit(0x0010, "w"));
    info.push_str(&special(0x0008, 0x0400, "s", "S", "-"));
    info.push_str(bit(0x0004, "r"));
    info.push_str(bit(0x0002, "w"));
    info.push_str(&special(0x0001, 0x0200, "t", "T", "-"));
    info
}

/// `WP_Filesystem_Base::getnumchmodfromh( $mode )`.
pub(crate) fn getnumchmodfromh(mode: &[u8]) -> String {
    let mut real: Vec<u8> = mode
        .iter()
        .copied()
        .filter(|c| matches!(c, b'w' | b'r' | b'x' | b'-'))
        .collect();
    while real.len() < 10 {
        real.insert(0, b'-');
    }
    let digit = |c: u8| match c {
        b'-' => 0u32,
        b'r' => 4,
        b'w' => 2,
        _ => 1,
    };
    let first = match real[0] {
        b'-' => '0',
        b'r' => '4',
        b'w' => '2',
        _ => '1',
    };
    let group = |from: usize| -> u32 { (from..from + 3).map(|i| digit(real[i])).sum() };
    format!("{first}{}{}{}", group(1), group(4), group(7))
}

impl FsDirect {
    pub(crate) fn get_contents(&self, file: &[u8]) -> Value {
        match fs::read(path_of(file)) {
            Ok(bytes) => Value::String(bytes),
            Err(_) => Value::Bool(false),
        }
    }

    pub(crate) fn get_contents_array(&self, file: &[u8]) -> Value {
        let Ok(bytes) = fs::read(path_of(file)) else {
            return Value::Bool(false);
        };
        let mut lines = PhpArray::new();
        let mut start = 0;
        let mut index = 0;
        while start < bytes.len() {
            let end = bytes[start..]
                .iter()
                .position(|c| *c == b'\n')
                .map_or(bytes.len(), |p| start + p + 1);
            lines.insert(Key::Int(index), Value::String(bytes[start..end].to_vec()));
            index += 1;
            start = end;
        }
        Value::Array(lines)
    }

    pub(crate) fn put_contents(&self, file: &[u8], contents: &[u8], mode: &Value) -> Value {
        if fs::write(path_of(file), contents).is_err() {
            return Value::Bool(false);
        }
        self.chmod(file, mode, false);
        Value::Bool(true)
    }

    pub(crate) fn cwd(&self) -> Value {
        use std::os::unix::ffi::OsStrExt;
        match std::env::current_dir() {
            Ok(dir) => Value::String(dir.as_os_str().as_bytes().to_vec()),
            Err(_) => Value::Bool(false),
        }
    }

    pub(crate) fn chdir(&self, dir: &[u8]) -> Value {
        boolean(std::env::set_current_dir(path_of(dir)).is_ok())
    }

    pub(crate) fn chgrp(&self, file: &[u8], group: &[u8], recursive: bool) -> Value {
        self.own(file, group, recursive, true)
    }

    pub(crate) fn chown(&self, file: &[u8], owner: &[u8], recursive: bool) -> Value {
        self.own(file, owner, recursive, false)
    }

    fn own(&self, file: &[u8], who: &[u8], recursive: bool, group: bool) -> Value {
        if !self.exists(file) {
            return Value::Bool(false);
        }
        let run = |path: &[u8]| {
            let who = String::from_utf8_lossy(who).into_owned();
            let spec = if group { format!(":{who}") } else { who };
            let path = path_of(path);
            Command::new("chown")
                .arg(spec)
                .arg(path)
                .output()
                .is_ok_and(|o| o.status.success())
        };
        if !recursive || !self.is_dir(file) {
            return boolean(run(file));
        }
        let Value::Array(list) = self.dirlist(file, true, false) else {
            return Value::Bool(false);
        };
        let mut base = if group {
            wprs_formatting::strings::trailingslashit(file)
        } else {
            file.to_vec()
        };
        if !group {
            base.push(b'/');
        }
        for (name, _) in list.iter() {
            let mut child = base.clone();
            child.extend_from_slice(&match name {
                Key::Int(i) => i.to_string().into_bytes(),
                Key::String(s) => s.clone(),
            });
            self.own(&child, who, recursive, group);
        }
        Value::Bool(true)
    }

    pub(crate) fn chmod(&self, file: &[u8], mode: &Value, recursive: bool) -> Value {
        let mut mode_value = mode.to_int();
        if !mode.to_bool() {
            if self.is_file(file) {
                mode_value = self.chmod_file;
            } else if self.is_dir(file) {
                mode_value = self.chmod_dir;
            } else {
                return Value::Bool(false);
            }
        }
        if !recursive || !self.is_dir(file) {
            let Ok(meta) = fs::metadata(path_of(file)) else {
                return Value::Bool(false);
            };
            if i64::from(meta.mode()) & 0o777 == mode_value {
                return Value::Bool(true);
            }
            return boolean(
                fs::set_permissions(path_of(file), fs::Permissions::from_mode(mode_value as u32))
                    .is_ok(),
            );
        }
        let base = wprs_formatting::strings::trailingslashit(file);
        if let Value::Array(list) = self.dirlist(&base, true, false) {
            for (name, _) in list.iter() {
                let mut child = base.clone();
                child.extend_from_slice(&match name {
                    Key::Int(i) => i.to_string().into_bytes(),
                    Key::String(s) => s.clone(),
                });
                self.chmod(&child, &Value::Int(mode_value), recursive);
            }
        }
        Value::Bool(true)
    }

    pub(crate) fn owner(&self, file: &[u8]) -> Value {
        match fs::metadata(path_of(file)) {
            Ok(meta) if meta.uid() != 0 => match stat_name(file, false) {
                Some(name) => text(&name),
                None => Value::Bool(false),
            },
            _ => Value::Bool(false),
        }
    }

    pub(crate) fn group(&self, file: &[u8]) -> Value {
        match fs::metadata(path_of(file)) {
            Ok(meta) if meta.gid() != 0 => match stat_name(file, true) {
                Some(name) => text(&name),
                None => Value::Bool(false),
            },
            _ => Value::Bool(false),
        }
    }

    pub(crate) fn getchmod(&self, file: &[u8]) -> String {
        match fs::metadata(path_of(file)) {
            Ok(meta) => {
                let octal = format!("{:o}", meta.mode());
                octal[octal.len().saturating_sub(3)..].to_owned()
            }
            Err(_) => "0".to_owned(),
        }
    }

    pub(crate) fn copy(
        &self,
        source: &[u8],
        destination: &[u8],
        overwrite: bool,
        mode: &Value,
    ) -> Value {
        if !overwrite && self.exists(destination) {
            return Value::Bool(false);
        }
        let result =
            fs::read(path_of(source)).and_then(|bytes| fs::write(path_of(destination), bytes));
        if mode.to_bool() {
            self.chmod(destination, mode, false);
        }
        boolean(result.is_ok())
    }

    pub(crate) fn move_path(&self, source: &[u8], destination: &[u8], overwrite: bool) -> Value {
        if !overwrite && self.exists(destination) {
            return Value::Bool(false);
        }
        if overwrite
            && self.exists(destination)
            && !self
                .delete(destination, true, &Value::Bool(false))
                .to_bool()
        {
            return Value::Bool(false);
        }
        if fs::rename(path_of(source), path_of(destination)).is_ok() {
            return Value::Bool(true);
        }
        if self.is_file(source)
            && self
                .copy(source, destination, overwrite, &Value::Bool(false))
                .to_bool()
            && self.exists(destination)
        {
            self.delete(source, false, &Value::Bool(false));
            return Value::Bool(true);
        }
        Value::Bool(false)
    }

    pub(crate) fn delete(&self, file: &[u8], recursive: bool, kind: &Value) -> Value {
        if file.is_empty() || file == b"0" {
            return Value::Bool(false);
        }
        let file: Vec<u8> = file
            .iter()
            .map(|c| if *c == b'\\' { b'/' } else { *c })
            .collect();
        if kind == &text("f") || self.is_file(&file) {
            return boolean(fs::remove_file(path_of(&file)).is_ok());
        }
        if !recursive && self.is_dir(&file) {
            return boolean(fs::remove_dir(path_of(&file)).is_ok());
        }
        let base = wprs_formatting::strings::trailingslashit(&file);
        let mut ok = true;
        if let Value::Array(list) = self.dirlist(&base, true, false) {
            for (name, info) in list.iter() {
                let mut child = base.clone();
                child.extend_from_slice(&match name {
                    Key::Int(i) => i.to_string().into_bytes(),
                    Key::String(s) => s.clone(),
                });
                let kind = match info {
                    Value::Array(a) => a.get_bytes(b"type").cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                if !self.delete(&child, recursive, &kind).to_bool() {
                    ok = false;
                }
            }
        }
        if path_of(&base).exists() && fs::remove_dir(path_of(&base)).is_err() {
            ok = false;
        }
        Value::Bool(ok)
    }

    pub(crate) fn exists(&self, path: &[u8]) -> bool {
        !path.is_empty() && path_of(path).exists()
    }

    pub(crate) fn is_file(&self, file: &[u8]) -> bool {
        !file.is_empty() && path_of(file).is_file()
    }

    pub(crate) fn is_dir(&self, path: &[u8]) -> bool {
        !path.is_empty() && path_of(path).is_dir()
    }

    pub(crate) fn is_readable(&self, file: &[u8]) -> bool {
        access(file, "-r")
    }

    pub(crate) fn is_writable(&self, path: &[u8]) -> bool {
        access(path, "-w")
    }

    pub(crate) fn atime(&self, file: &[u8]) -> Value {
        match fs::metadata(path_of(file))
            .ok()
            .and_then(|m| secs(m.accessed()))
        {
            Some(t) => Value::Int(t),
            None => Value::Bool(false),
        }
    }

    pub(crate) fn mtime(&self, file: &[u8]) -> Value {
        match fs::metadata(path_of(file))
            .ok()
            .and_then(|m| secs(m.modified()))
        {
            Some(t) => Value::Int(t),
            None => Value::Bool(false),
        }
    }

    pub(crate) fn size(&self, file: &[u8]) -> Value {
        match fs::metadata(path_of(file)) {
            Ok(meta) => Value::Int(meta.len() as i64),
            Err(_) => Value::Bool(false),
        }
    }

    pub(crate) fn touch(&self, file: &[u8], time: &Value, atime: &Value, now: i64) -> Value {
        let time = if time == &Value::Int(0) {
            now
        } else {
            time.to_int()
        };
        let atime = if atime == &Value::Int(0) {
            now
        } else {
            atime.to_int()
        };
        let at = |t: i64| UNIX_EPOCH + Duration::from_secs(t.max(0) as u64);
        let opened = if self.is_dir(file) {
            fs::File::open(path_of(file))
        } else {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path_of(file))
        };
        let Ok(handle) = opened else {
            return Value::Bool(false);
        };
        let times = fs::FileTimes::new()
            .set_accessed(at(atime))
            .set_modified(at(time));
        boolean(handle.set_times(times).is_ok())
    }

    pub(crate) fn mkdir(&self, path: &[u8], chmod: &Value, chown: &Value, chgrp: &Value) -> Value {
        let path = wprs_formatting::strings::untrailingslashit(path);
        if path.is_empty() || path == b"0" {
            return Value::Bool(false);
        }
        let chmod = if chmod.to_bool() {
            chmod.clone()
        } else {
            Value::Int(self.chmod_dir)
        };
        if fs::create_dir(path_of(&path)).is_err() {
            return Value::Bool(false);
        }
        self.chmod(&path, &chmod, false);
        if chown.to_bool() {
            self.chown(&path, &b(chown), false);
        }
        if chgrp.to_bool() {
            self.chgrp(&path, &b(chgrp), false);
        }
        Value::Bool(true)
    }

    pub(crate) fn rmdir(&self, path: &[u8], recursive: bool) -> Value {
        self.delete(path, recursive, &Value::Bool(false))
    }

    pub(crate) fn dirlist(&self, path: &[u8], include_hidden: bool, recursive: bool) -> Value {
        let (limit_file, path) = if self.is_file(path) {
            (Some(basename(path)), dirname(path))
        } else {
            (None, path.to_vec())
        };
        if !self.is_dir(&path) || !self.is_readable(&path) {
            return Value::Bool(false);
        }
        let Ok(entries) = fs::read_dir(path_of(&path)) else {
            return Value::Bool(false);
        };
        let base = wprs_formatting::strings::trailingslashit(&path);
        let mut out = PhpArray::new();
        for entry in entries.flatten() {
            use std::os::unix::ffi::OsStrExt;
            let name = entry.file_name().as_bytes().to_vec();
            if !include_hidden && name.first() == Some(&b'.') {
                continue;
            }
            if limit_file.as_ref().is_some_and(|l| *l != name) {
                continue;
            }
            let mut full = base.clone();
            full.extend_from_slice(&name);
            let perms = gethchmod_from(&self.getchmod(&full));
            let mut row = PhpArray::new();
            put(&mut row, "name", Value::String(name.clone()));
            put(
                &mut row,
                "permsn",
                text(&getnumchmodfromh(perms.as_bytes())),
            );
            put(&mut row, "perms", text(&perms));
            put(&mut row, "number", Value::Bool(false));
            put(&mut row, "owner", self.owner(&full));
            put(&mut row, "group", self.group(&full));
            put(&mut row, "size", self.size(&full));
            let mtime = self.mtime(&full);
            put(&mut row, "lastmodunix", mtime.clone());
            match mtime {
                Value::Int(t) => {
                    let (date, time) = gmdate_parts(t);
                    put(&mut row, "lastmod", text(&date));
                    put(&mut row, "time", text(&time));
                }
                _ => {
                    put(&mut row, "lastmod", Value::Bool(false));
                    put(&mut row, "time", Value::Bool(false));
                }
            }
            let is_dir = self.is_dir(&full);
            put(&mut row, "type", text(if is_dir { "d" } else { "f" }));
            if is_dir {
                put(
                    &mut row,
                    "files",
                    if recursive {
                        self.dirlist(&full, include_hidden, recursive)
                    } else {
                        Value::Array(PhpArray::new())
                    },
                );
            }
            // `perms` precedes `permsn` in the pinned structure.
            let ordered = reorder(row);
            out.insert(Key::from_bytes(name), Value::Array(ordered));
        }
        Value::Array(out)
    }
}

/// Puts the dirlist row keys in the order of the pinned source.
fn reorder(row: PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for key in [
        "name",
        "perms",
        "permsn",
        "number",
        "owner",
        "group",
        "size",
        "lastmodunix",
        "lastmod",
        "time",
        "type",
        "files",
    ] {
        if let Some(v) = row.get_bytes(key.as_bytes()) {
            put(&mut out, key, v.clone());
        }
    }
    out
}

/// Runs one `[ method, args... ]` step of a differential script; `now` is `time()`.
pub(crate) fn call(fs_direct: &FsDirect, method: &str, args: &[Value], now: i64) -> Value {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let bytes = |i: usize| b(&arg(i));
    let flag = |i: usize| arg(i).to_bool();
    let default = |i: usize, fallback: Value| args.get(i).cloned().unwrap_or(fallback);
    match method {
        "get_contents" => fs_direct.get_contents(&bytes(0)),
        "get_contents_array" => fs_direct.get_contents_array(&bytes(0)),
        "put_contents" => {
            fs_direct.put_contents(&bytes(0), &bytes(1), &default(2, Value::Bool(false)))
        }
        "cwd" => fs_direct.cwd(),
        "chdir" => fs_direct.chdir(&bytes(0)),
        "chgrp" => fs_direct.chgrp(&bytes(0), &bytes(1), flag(2)),
        "chown" => fs_direct.chown(&bytes(0), &bytes(1), flag(2)),
        "chmod" => fs_direct.chmod(&bytes(0), &default(1, Value::Bool(false)), flag(2)),
        "owner" => fs_direct.owner(&bytes(0)),
        "group" => fs_direct.group(&bytes(0)),
        "getchmod" => text(&fs_direct.getchmod(&bytes(0))),
        "gethchmod" => text(&gethchmod_from(&fs_direct.getchmod(&bytes(0)))),
        "getnumchmodfromh" => text(&getnumchmodfromh(&bytes(0))),
        "copy" => fs_direct.copy(
            &bytes(0),
            &bytes(1),
            flag(2),
            &default(3, Value::Bool(false)),
        ),
        "move" => fs_direct.move_path(&bytes(0), &bytes(1), flag(2)),
        "delete" => fs_direct.delete(&bytes(0), flag(1), &default(2, Value::Bool(false))),
        "exists" => boolean(fs_direct.exists(&bytes(0))),
        "is_file" => boolean(fs_direct.is_file(&bytes(0))),
        "is_dir" => boolean(fs_direct.is_dir(&bytes(0))),
        "is_readable" => boolean(fs_direct.is_readable(&bytes(0))),
        "is_writable" => boolean(fs_direct.is_writable(&bytes(0))),
        "atime" => fs_direct.atime(&bytes(0)),
        "mtime" => fs_direct.mtime(&bytes(0)),
        "size" => fs_direct.size(&bytes(0)),
        "touch" => fs_direct.touch(
            &bytes(0),
            &default(1, Value::Int(0)),
            &default(2, Value::Int(0)),
            now,
        ),
        "mkdir" => fs_direct.mkdir(
            &bytes(0),
            &default(1, Value::Bool(false)),
            &default(2, Value::Bool(false)),
            &default(3, Value::Bool(false)),
        ),
        "rmdir" => fs_direct.rmdir(&bytes(0), flag(1)),
        "dirlist" => fs_direct.dirlist(&bytes(0), default(1, Value::Bool(true)).to_bool(), flag(2)),
        _ => Value::String(format!("unknown method {method}").into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_strings() {
        assert_eq!(gethchmod_from("644"), "urw-r--r--");
        assert_eq!(gethchmod_from("755"), "urwxr-xr-x");
        assert_eq!(getnumchmodfromh(b"urw-r--r--"), "0644");
        assert_eq!(getnumchmodfromh(b"drwxrwxrwx"), "0777");
        assert_eq!(getnumchmodfromh(b""), "0000");
    }

    #[test]
    fn dates() {
        assert_eq!(gmdate_parts(0), ("Jan 1".to_owned(), "12:00:00".to_owned()));
        assert_eq!(
            gmdate_parts(1_700_000_000),
            ("Nov 14".to_owned(), "10:13:20".to_owned())
        );
    }

    #[test]
    fn paths() {
        assert_eq!(basename(b"/a/b.txt"), b"b.txt");
        assert_eq!(dirname(b"/a/b.txt"), b"/a");
        assert_eq!(dirname(b"b.txt"), b".");
        assert_eq!(dirname(b"/b"), b"/");
    }
}
