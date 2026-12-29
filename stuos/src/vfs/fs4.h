#ifndef FS4_H
#define FS4_H

#include <uapi/stddef.h>
#include <uapi/stdint.h>
#include <uapi/types.h>

struct VNodeData {
    uint64_t inode;
    uint64_t mount_id;
};

struct VNodeOps;

struct VNode {
    struct VNodeData id;
    const struct VNodeOps *operations;
};

struct File {};

ssize_t c_read_file(
    const struct File *vnode,
    off_t offset,
    void *output_buf,
    size_t num_bytes
);

size_t c_write_file(
    const struct File *vnode,
    off_t offset,
    const void *input_buf,
    size_t num_bytes
);

#endif