#if canImport(Glibc)
import Glibc
#elseif canImport(Musl)
import Musl
#endif

func die(_ what: String) -> Never {
    perror(what)
    exit(1)
}

func writeFile(_ path: String, _ text: String) {
    let fd = open(path, O_WRONLY)
    if fd < 0 { die("open \(path)") }
    defer { close(fd) }
    let n = text.withCString { write(fd, $0, strlen($0)) }
    if n < 0 { die("write \(path)") }
}

let root = "/sys/fs/cgroup"

print("Enter binary path (e.g. /bin/sleep):")
guard let binary = readLine(), !binary.isEmpty else {
    print("Failed to read binary path")
    exit(1)
}

// 1. Make the group
let cg = root + "/orbit-\(getpid())"
if mkdir(cg, 0o755) != 0 && errno != EEXIST { die("mkdir \(cg)") }

// 2. Limits
writeFile(cg + "/memory.max", "209715200")  // 200 MB
writeFile(cg + "/cpu.max", "50000 100000")  // half a core
writeFile(cg + "/pids.max", "50")

// 3. Launch
var pid: pid_t = 0
let argv: [UnsafeMutablePointer<CChar>?] = [strdup(binary), nil]
let envp: [UnsafeMutablePointer<CChar>?] = [
    strdup("PATH=/usr/local/bin:/usr/bin:/bin"),
    strdup("HOME=/root"),
    strdup("TERM=xterm"),
    nil,
]
let rc = posix_spawn(&pid, binary, nil, nil, argv, envp)
if rc != 0 {
    print("posix_spawn failed:", String(cString: strerror(rc)))
    rmdir(cg)
    exit(1)
}

// 4. Put it in the group
writeFile(cg + "/cgroup.procs", String(pid))
print("started pid \(pid) in \(cg)")

// 5. Wait, then clean up
var status: Int32 = 0
waitpid(pid, &status, 0)
rmdir(cg)
