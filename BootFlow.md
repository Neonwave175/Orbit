```mermaid
flowchart TD
    Start["Start"] --> GRUB["Launch GRUB"]

    GRUB --> LC["LunaCore"]
    GRUB --> LX["Linux"]

    subgraph LunaCore["LunaCore Branch (seL4)"]
        LC --> SeL4["Start seL4"]
        SeL4 --> LCDecrypt["Decrypt Disk"]
        LCDecrypt --> SignKey["Sign Key"]
        SignKey --> StartOrbit["Start Orbit"]
        StartOrbit --> Verify["Verify Signs"]
    end

    subgraph Linux["Linux Branch"]
        LX --> WaitKey["Wait for key"]
        WaitKey --> LXDecrypt["Decrypt Disk"]
        LXDecrypt --> LoadKernel["Load Kernel"]
        LoadKernel --> OrbitED["Launch OrbitED"]
        OrbitED --> SystemD["Launch SystemD"]
        SystemD --> Other["Launch Other Stuff (Under Orbit)"]
    end

    SignKey --> LXDecrypt
    StartOrbit --> OrbitED
    Verify --> SystemD
```
