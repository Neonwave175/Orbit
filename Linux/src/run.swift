#if canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif
import COrbitShims

// Runs as PID 1 inside the new namespaces
func runChild(root: String, waitFd: Int32, cmd: [String]) -> Never {
    // Wait until the parent has put us in the cgroup
    var b: UInt8 = 0
    _ = read(waitFd, &b, 1)
    close(waitFd)

    let msBind: UInt = 4096
    let msRec: UInt = 16384
    let msPrivate: UInt = 262144
    let mntDetach: Int32 = 2

    // 1. Stop mount changes leaking back to the Pi
    if mount(nil, "/", nil, msRec | msPrivate, nil) != 0 { die("mount private") }

    // 2. pivot_root needs the new root to be a mount point
    if mount(root, root, nil, msBind | msRec, nil) != 0 { die("bind root") }

    // 3. /proc for the new PID namespace
    if mount("proc", root + "/proc", "proc", 0, nil) != 0 { die("mount proc") }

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

func runParent(root: String, cmd: [String]) {
    // 1. cgroup + limits
    let cg = "/sys/fs/cgroup/orbit-\(getpid())"
    if mkdir(cg, 0o755) != 0 && errno != EEXIST { die("mkdir \(cg)") }
    writeFile(cg + "/memory.max", "209715200")   // needs the memory controller
    writeFile(cg + "/cpu.max", "50000 100000")
    writeFile(cg + "/pids.max", "50")

    // 2. new namespaces
    let flags = CLONE_NEWNS | CLONE_NEWUTS | CLONE_NEWIPC | CLONE_NEWNET | CLONE_NEWPID
    if unshare(flags) != 0 { die("unshare") }

    // 3. spawn ourselves as the child, with a pipe so it can wait
    var fds: [Int32] = [0, 0]
    if pipe(&fds) != 0 { die("pipe") }

    var pid: pid_t = 0
    let argv = cstrings([CommandLine.arguments[0], "--child", root, String(fds[0])] + cmd)
    let rc = posix_spawn(&pid, "/proc/self/exe", nil, nil, argv, cleanEnv())
    if rc != 0 { print("spawn failed:", String(cString: strerror(rc))); rmdir(cg); exit(1) }
    close(fds[0])

    // 4. put the child in the cgroup, then let it go
    writeFile(cg + "/cgroup.procs", String(pid))
    var go: UInt8 = 1
    _ = write(fds[1], &go, 1)
    close(fds[1])

    // 5. wait and clean up
    var status: Int32 = 0
    waitpid(pid, &status, 0)
    rmdir(cg)
}
