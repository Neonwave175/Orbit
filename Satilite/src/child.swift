#if canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif
import COrbitShims

// Mounts a small private tmpfs on <root>/dev and bind-mounts a few safe devices into it
func setupDev(root: String) {
    let msBind: UInt = 4096
    let msNoSuid: UInt = 2

    let rc = "mode=755,size=64k".withCString { data in
        mount("tmpfs", root + "/dev", "tmpfs", msNoSuid, data)
    }
    if rc != 0 { die("mount /dev tmpfs") }

    for name in ["null", "zero", "full", "random", "urandom", "tty"] {
        let target = root + "/dev/" + name
        let fd = open(target, O_CREAT | O_WRONLY, 0o666)
        if fd < 0 { die("create \(target)") }
        close(fd)
        if mount("/dev/" + name, target, nil, msBind, nil) != 0 {
            die("bind /dev/\(name)")
        }
    }
}

// Runs as PID 1 inside the new namespaces
func runChild(root: String, waitFd: Int32, cmd: [String]) -> Never {
    // Wait until the parent has put us in the cgroup
    var b: UInt8 = 0
    _ = read(waitFd, &b, 1)
    close(waitFd)

    // Flag values written out in case musl doesn't expose the names
    let msBind: UInt = 4096
    let msRec: UInt = 16384
    let msPrivate: UInt = 262144
    let mntDetach: Int32 = 2

    // 1. Stop mount changes leaking back to the Pi
    if mount(nil, "/", nil, msRec | msPrivate, nil) != 0 { die("mount private") }

    // 2. pivot_root needs the new root to be a mount point
    if mount(root, root, nil, msBind | msRec, nil) != 0 { die("bind root") }

    // 3. /proc and /dev, while the host's /dev is still visible
    if mount("proc", root + "/proc", "proc", 0, nil) != 0 { die("mount proc") }
    setupDev(root: root)

    // 4. Hostname
    if sethostname("orbit", 5) != 0 { die("sethostname") }

    // 5. Swap the root, then throw the old one away
    let oldRoot = root + "/.old"
    if mkdir(oldRoot, 0o700) != 0 && errno != EEXIST { die("mkdir .old") }
    if orbit_pivot_root(root, oldRoot) != 0 { die("pivot_root") }
    if chdir("/") != 0 { die("chdir") }
    if umount2("/.old", mntDetach) != 0 { die("umount old root") }
    if rmdir("/.old") != 0 { die("rmdir .old") }

    // 6. Remove powers last, since everything above needs them
    if orbit_set_no_new_privs() != 0 { die("no_new_privs") }
    if orbit_drop_all_caps() != 0 { die("drop caps") }

    execve(cmd[0], cstrings(cmd), cleanEnv())
    die("exec \(cmd[0])")
}
