#include "vfs/fs4.h"
#include "debugging.h"
#include "kern_libc.h"
#include <uapi/stat.h>
#include <uapi/stdint.h>
#include <uapi/stdbool.h>
#include <uapi/fcntl.h>
#include <uapi/types.h>

#define ROOT_INODE_NUM 69
#define TMPFS_DEV 70

static struct stat tmpfs_stat_file(struct VNodeData id) {
    if(id.mount_id != 0) HCF

    switch(id.inode) {
        case ROOT_INODE_NUM:
        case TMPFS_DEV:
        return (struct stat) {
            .st_ino = id.inode,
            .st_mode = S_IFDIR,
            .st_size = 0,//TODO
        };
    }

    HCF
}

static const struct VNodeOps TMPFS_DEV_OPERATIONS = {
    .stat_file = tmpfs_stat_file,
    .isatty = false,
};

static size_t tmpfs_read_dirents(struct VNodeData, size_t dirent_index, struct dirent* dirent_buf, struct VNode* vnode_buf, size_t dirent_count) {
    struct dirent dirents[] = {
        [0] = {
            .d_ino = TMPFS_DEV,
            .d_name = "dev"
        }
    };
    struct VNode vnodes[] = {
        [0] = {
            .id = {
                .inode = TMPFS_DEV,
                .mount_id = 0
            },
            .operations = &TMPFS_DEV_OPERATIONS
        }
    };

    const uint64_t num_dirents = sizeof(dirents) / sizeof(struct dirent);
    if(num_dirents != sizeof(vnodes)/sizeof(struct VNode)) HCF

    uint64_t i=0;
    while((i+dirent_index) < num_dirents && i < dirent_count) {
        if(dirent_buf) dirent_buf[i] = dirents[i+dirent_index];
        if(vnode_buf) vnode_buf[i] = vnodes[i+dirent_index];
        i++;
    }

    return i;
}

static const struct VNodeOps TMPFS_ROOT_OPERATIONS = {
    .stat_file = tmpfs_stat_file,
    .read_dirents = tmpfs_read_dirents,
    .isatty = false,
};

void mount_bootstrap() {
    vfs_add_mount("/",
        (struct VNode) {
            .id = {
                .inode = ROOT_INODE_NUM,
                .mount_id = 0
            },
            .operations = &TMPFS_ROOT_OPERATIONS,
        }
    );
}