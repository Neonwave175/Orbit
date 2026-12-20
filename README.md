# Orbit For LunaOS

## Boot Flow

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

### Sequence Summary

**LunaCore (seL4)**
1. **Start** → **Launch GRUB** → **LunaCore**
2. **Start seL4**
3. **Decrypt Disk**
4. **Sign Key** — hands key off to the Linux branch's *Decrypt Disk*
5. **Start Orbit** — signals the Linux branch to *Launch OrbitED*
6. **Verify Signs** — signals the Linux branch to *Launch SystemD*

**Linux**
1. **Start** → **Launch GRUB** → **Linux**
2. **Wait for key** — receives key from LunaCore's *Sign Key*
3. **Decrypt Disk** → **Load Kernel**
4. **Launch OrbitED** — coordinated with LunaCore's *Start Orbit*
5. **Launch SystemD** — coordinated with LunaCore's *Verify Signs*
6. **Launch Other Stuff (Under Orbit)**

Nandri Vanakkam
