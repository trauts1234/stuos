#ifndef FS4_H
#define FS4_H

#include <uapi/stddef.h>
#include <uapi/stdint.h>
#include <uapi/stdbool.h>
#include <uapi/types.h>
#include <uapi/stat.h>
#include <uapi/dirent.h>

struct VNodeData {
    uint64_t inode;
    uint64_t mount_id;
};

struct VNode;

typedef struct stat (*StatFile)(struct VNodeData id);

typedef size_t (*ReadDirents)(
    struct VNodeData inode_num,
    size_t dirent_index,
    struct dirent *dirent_buf,
    struct VNode *vnode_buf,
    size_t dirent_count
);

typedef size_t (*WriteFile)(
    struct VNodeData inode_num,
    off_t offset,
    const void *input_buf,
    size_t num_bytes
);

typedef ssize_t (*ReadFile)(
    struct VNodeData inode_num,
    off_t offset,
    void *output_buf,
    size_t num_bytes
);

typedef int (*CreateInode)(
    struct VNodeData parent_inode_num,
    mode_t new_inode_type,
    const char *name
);

typedef void (*FTruncate)(
    struct VNodeData inode_num,
    size_t len
);

/* Struct definition */
struct VNodeOps {
    StatFile     stat_file;
    ReadDirents  read_dirents;
    WriteFile    write_file;
    ReadFile     read_file;
    CreateInode  create_inode;
    FTruncate    ftruncate;
    bool         isatty;
};

struct VNode {
    struct VNodeData id;
    const struct VNodeOps *operations;
};

/// mounts filesystem_root on top of mount_against
void vfs_add_mount(const char *mount_against, struct VNode filesystem_root);

//gets the VNode at `path`
struct VNode vfs_get(const char* cwd_path, const char* path, int open_flags);

//automatically fills in the cwd
struct VNode vfs_get_auto_cwd(const char* path, int open_flags);

#endif