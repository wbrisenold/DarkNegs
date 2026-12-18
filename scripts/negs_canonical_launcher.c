#define _GNU_SOURCE
#include <limits.h>
#include <stdlib.h>
#include <unistd.h>

int main(int argc, char **argv) {
    (void)argc;
    setenv("NEGS_PROFILE_DIR", "/tmp/negs-canonical-profile", 1);
    setenv("NEGS_ALLOW_MULTIPLE", "0", 1);
    setenv("SPEKTRAFILM_ROOT", "/home/ken/Work/DarkNegs", 1);
    setenv("SPEKTRAFILM_F32_CLI", "/home/ken/Work/DarkNegs/scripts/negs-export-bridge", 1);
    setenv("SPEKTRAFILM_BACKEND", "wgpu", 1);
    setenv("SPEKTRAFILM_REQUIRE_GPU", "1", 1);
    execv("/home/ken/Work/DarkNegs/app/target/release/Negs", argv);
    return 127;
}
