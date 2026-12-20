// Runs as PID 1 inside the new namespaces
func runChild(root: String, waitFd: Int32, cmd: [String]) -> Never {
    var b: UInt8 = 0
    _ = read(waitFd, &b, 1)                 // wait until the parent put us in the cgroup
    close(waitFd)

    if mount(nil, "/", nil, UInt(MS_REC | MS_PRIVATE), nil) != 0 { die("mount private") }
    if mount("proc", root + "/proc", "proc", 0, nil) != 0 { die("mount proc") }
    if sethostname("orbit", 5) != 0 { die("sethostname") }
    if chroot(root) != 0 { die("chroot") }
    if chdir("/") != 0 { die("chdir") }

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

    // 2. new namespaces (apply to children; the PID one only to children)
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
