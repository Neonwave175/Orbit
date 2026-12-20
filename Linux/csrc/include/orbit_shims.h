#pragma once

// Each returns 0 on success, -1 on error (errno is set).
int orbit_pivot_root(const char *new_root, const char *put_old);
int orbit_set_no_new_privs(void);
int orbit_drop_all_caps(void);   // empties the bounding set, then clears effective/permitted/inheritable
