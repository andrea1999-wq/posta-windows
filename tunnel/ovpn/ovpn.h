// The little of OpenVPN's core that posta-tunnel needs, in C for Go.
#pragma once
#ifdef __cplusplus
extern "C" {
#endif
// NULL if the file can't be used: why is then "kind|words", to be freed.
void *ovpn_new(const char *config, const char *user, const char *word, char **why);
// Stays here until it's over.
void ovpn_run(void *core);
// A packet from the private network towards the server.
void ovpn_send(void *core, const void *data, int size);
void ovpn_again(void *core);
void ovpn_stop(void *core);
#ifdef __cplusplus
}
#endif
