// The little of ZeroTier's core that posta-tunnel needs, in C for Go. Addresses are 4 or 16 bytes, as in Go.
#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
void *zt_new(int64_t now);
void zt_free(void *node);
uint64_t zt_address(void *node);
int zt_join(void *node, uint64_t network);
// From the wire. Gives when to call zt_tasks at the latest.
int64_t zt_wire(void *node, int64_t now, int64_t socket, const void *ip, int ipSize, int port, const void *data, int size);
int64_t zt_tasks(void *node, int64_t now);
// From the private network.
int64_t zt_frame(void *node, int64_t now, uint64_t network, uint64_t from, uint64_t to, int type, const void *data, int size);
// To be asked for this address by the others of the network.
void zt_answer_for(void *node, uint64_t network, const void *ip, int ipSize);
#ifdef __cplusplus
}
#endif
