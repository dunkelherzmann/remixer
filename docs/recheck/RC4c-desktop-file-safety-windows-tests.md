# RC4c Windows file safety

## Running the tests

Use a disposable Windows checkout of `6389c73a7ae3dc481b949b71a2ff032acca6e887` on NTFS.
Save the block below as `rc4c.py` at its root and run `python -X utf8 rc4c.py` with
`PYTHONUTF8=1` in the environment. The Opus test needs ffmpeg. The script edits the
test modules in that checkout, so start with a fresh copy each time. It ports the
existing Rust assertions and gives `rc4/mutate.py` the Windows mutations through
`MUTANTS`. Compare `at_head` and `mutated` in `results.json` and read each panic in
`results.log`. Only a passing baseline and a failure at the intended assertion count.

```python
from pathlib import Path
import json, os, subprocess, sys

root = Path("docs/recheck")
jobs = Path("core/src/jobs/tests.rs")
ffi = Path("ffi/src/real/tests.rs")
tests = jobs.read_text()
def port(name, edits):
    global tests
    pos = tests.index("fn " + name + "(")
    start = tests.rindex("\n\n", 0, pos)
    end = tests.index("\n}", pos) + 2
    body = tests[pos:end]
    for first, last, replacement in edits:
        a = body.index(first)
        b = body.index(last, a) + len(last)
        body = body[:a] + replacement + body[b:]
    tests = tests[:start] + "\n\n#[cfg(windows)]\n#[test]\n" + body + tests[end:]

port("rollback_leaves_newly_linked_opus_comments_alone", [])
port("desktop_retry_keeps_tracklist_in_the_chosen_folder", [
    ("use std::os::unix", ";", ""),
    ("std::fs::set_permissions", "0o555)).unwrap();", """
    let acl = |args: &[&str]| assert!(std::process::Command::new("icacls")
        .arg(&music).args(args).output().unwrap().status.success());
    acl(&["/deny", "*S-1-1-0:(WD,AD)"]);"""),
    ("std::fs::set_permissions", "0o755)).unwrap();", 'acl(&["/remove:d", "*S-1-1-0"]);')
])
port("user_attribute_survives_tagging_and_undo", [
    ("use rustix", "use std::fs::File;", ""),
    ("fsetxattr(", "    .unwrap();", """
    let stream = format!("{}:remixer", a.display());
    std::fs::write(&stream, b"saved").unwrap();"""),
    ("let mut buf", 'b"saved");', 'assert_eq!(std::fs::read(&stream).unwrap(), b"saved");')
])
port("tagged_copy_preserves_private_permissions", [
    ("use std::{fs", ";", ""),
    ("fs::set_permissions", 'join("copy.wav");', """
    let shared = env.dir.join("shared");
    std::fs::create_dir(&shared).unwrap();
    let dest = shared.join("copy.wav");
    let ps = |script: &str| assert!(std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("SRC", &path).env("DST", &dest).env("DIR", &shared)
        .status().unwrap().success());
    ps(r#"
        $ErrorActionPreference = 'Stop'
        $me = [Security.Principal.WindowsIdentity]::GetCurrent().User
        $acl = Get-Acl $env:SRC
        $acl.SetAccessRuleProtection($true, $false)
        $acl.SetAccessRule([Security.AccessControl.FileSystemAccessRule]::new($me,'FullControl','Allow'))
        Set-Acl $env:SRC $acl
        $rules = (Get-Acl $env:SRC).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
        if ($rules.Count -ne 1 -or $rules[0].IdentityReference -ne $me) { exit 1 }
        icacls $env:DIR /grant '*S-1-1-0:(OI)(CI)R' | Out-Null
        exit $LASTEXITCODE
    "#);"""),
    ("assert_eq!(", "    );", """
    ps(r#"
        $ErrorActionPreference = 'Stop'
        $rules = (Get-Acl $env:DST).GetAccessRules($true,$true,[Security.Principal.SecurityIdentifier])
        foreach ($rule in $rules) {
            if ($rule.IdentityReference.Value -eq 'S-1-1-0' -and
                $rule.AccessControlType -eq 'Allow' -and ($rule.FileSystemRights -band 1)) {
                throw 'Everyone can read the tagged copy'
            }
        }
    "#);""")
])
jobs.write_bytes(tests.encode())
name = "batch_rejects_junction_and_lossy_names"
ffi.write_bytes((ffi.read_text() + r'''
#[cfg(windows)]
#[test]
fn batch_rejects_junction_and_lossy_names() {
    use std::os::windows::ffi::OsStringExt;
    let env = Env::new("batch-junction");
    let source = env.file("Music/File.wav", &[(440.0, 3.0)]);
    env.file("Outside/Other.wav", &[(440.0, 3.0)]);
    let dir = env.dir.join("in/Music");
    let link = dir.join("junction");
    assert!(std::process::Command::new("cmd").args(["/d","/c","mklink","/J"])
        .current_dir(&dir).args(["junction", r"..\Outside"]).output().unwrap().status.success());
    assert!(batch_kind(&link).unwrap().is_none());
    let mut found = Vec::new();
    audio_in(&dir, &mut found, &mut Vec::new()).unwrap();
    assert_eq!(found, vec![PathBuf::from(&source)]);
    let mut bad = std::ffi::OsString::from_wide(&[0xd800]);
    bad.push(".wav");
    fs::copy(source, dir.join(bad)).unwrap();
    assert!(env.real.add(vec![dir.display().to_string()], AddWay::Batch).is_err());
    assert!(path_of("file:///bad-%ff.wav").is_err());
}
''').encode())

mutants = []
def mutant(entry, path, old, new, test, crate="hrx-core"):
    mutants.append(dict(id="W"+entry, entries=["B"+entry.rstrip("a")],
                        file=path, old=old, new=new, tests=[crate+":"+test]))

mutant("57", "ffi/src/real.rs", "meta.file_attributes() & 0x400 != 0",
       "false", name, "hrx-ffi")
mutant("126a", "core/src/jobs/outputs.rs", "self.id.modified = now.modified;",
       "self.id = now.clone();", "undo_rejects_replaced_recordings_even_when_the_audio_matches")
mutant("172", "core/src/tags/undo.rs", "return replace(part, path);",
       "return fs::rename(part, path);", "user_attribute_survives_tagging_and_undo")
mutant("204", "core/src/tags/mod.rs", ".set_permissions(permissions)",
       ".sync_all()", "tagged_copy_preserves_private_permissions")
for folder in ("rc4", "rc4b"):
    for m in json.loads((root / folder / "mutants.json").read_text()):
        if m["id"] in ("M-B244", "M-B126d"):
            mutants.append(m)
        if m["id"] in ("M-B57b", "M-B57c"):
            m["tests"] = ["hrx-ffi:"+name]
            mutants.append(m)
for m in mutants:
    assert Path(m["file"]).read_text().count(m["old"]) == 1, m["id"]
Path("windows.json").write_text(json.dumps(mutants))
os.environ["MUTANTS"] = str(Path("windows.json").resolve())
os.environ.setdefault("ONLY", ",".join(m["id"] for m in mutants))
subprocess.run([sys.executable, root / "rc4/mutate.py", "results.json"], check=True)
```
