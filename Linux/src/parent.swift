#if canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif

// true  = container shares the Pi's network (needed for apk, no isolation)
// false = container gets its own empty network namespace
let shareHostNetwork = true

func runParent(root: String, cmd: [String]) {
    // 1. cgroup + limits
    let cg = "/sys/fs/cgroup/orbit-\(getpid())"
    if mkdir(cg, 0o755) != 0 && errno != EEXIST { die("mkdir \(cg)") }
    writeFile(cg + "/memory.max", "209715200")   // needs the memory controller
    writeFile(cg + "/cpu.max", "50000 100000")
    writeFile(cg + "/pids.max", "50")

    // 2. new namespaces
    var flags = CLONE_NEWNS | CLONE_NEWUTS | CLONE_NEWIPC | CLONE_NEWPID
    if !shareHostNetwork { flags |= CLONE_NEWNET }
    if unshare(flags) != 0 { die("unshare") }

    // 3. spawn ourselves as the child, with a pipe so it can wait
    var fds: [Int32] = [0, 0]
    if pipe(&fds) != 0 { die("pipe") }

    var pid: pid_t = 0
    let argv = cstrings([CommandLine.arguments[0], "--child", root, String(fds[0])] + cmd)
    let rc = posix_spawn(&pid, "/proc/self/exe", nil, nil, argv, cleanEnv())
    if rc != 0 {
        print("spawn failed:", String(cString: strerror(rc)))
        rmdir(cg)
        exit(1)
    }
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
