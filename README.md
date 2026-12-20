# Orbit For LunaOS

## Boot Flow

Boot Flow in BootFlow.md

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
