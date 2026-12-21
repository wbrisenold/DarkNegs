#define _GNU_SOURCE
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
    (void)argc;
    char self[PATH_MAX];
    ssize_t length = readlink("/proc/self/exe", self, sizeof(self) - 1);
    if (length <= 0 || (size_t)length >= sizeof(self)) return 127;
    self[length] = '\0';
    char *slash = strrchr(self, '/');
    if (!slash) return 127;
    *slash = '\0';
    char bridge[PATH_MAX];
    if (snprintf(bridge, sizeof(bridge), "%s/spektrafilm", self) >= (int)sizeof(bridge)) return 127;
    setenv("NEGS_ALLOW_MULTIPLE", "1", 1);
    setenv("NEGS_BUNDLE_ROOT", self, 1);
    setenv("SPEKTRAFILM_ROOT", self, 1);
    char data[PATH_MAX];
    if (snprintf(data, sizeof(data), "%s/data", self) < (int)sizeof(data)) {
        setenv("SPEKTRAFILM_DATA_DIR", data, 1);
    }
    setenv("SPEKTRAFILM_F32_CLI", bridge, 1);
    setenv("SPEKTRAFILM_BACKEND", "wgpu", 1);
    setenv("SPEKTRAFILM_REQUIRE_GPU", "1", 1);
    char app[PATH_MAX];
    if (snprintf(app, sizeof(app), "%s/Negs.core", self) >= (int)sizeof(app)) return 127;
    argv[0] = app;
    execv(app, argv);
    perror(app);
    return 127;
}
