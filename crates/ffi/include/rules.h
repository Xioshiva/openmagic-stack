/* The rules engine as a C library. Everything is JSON text in UTF-8, see docs/HOST.md.
 *
 *     RulesHost *host = rules_new();
 *     char *answer = rules_handle(host, "{\"type\": \"hello\"}");
 *     puts(answer);
 *     rules_free_text(answer);
 *     rules_free(host);
 */
#ifndef RULES_H
#define RULES_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct RulesHost RulesHost;

/* A host with all cards, for as many games as you like. NULL if that fails. */
RulesHost *rules_new(void);

/* Answers a request. Never NULL. Give every answer back with rules_free_text.
 * Threads may share a host and then wait for each other. */
char *rules_handle(const RulesHost *host, const char *request);

void rules_free_text(char *text);

/* Gives back a host with all its games. */
void rules_free(RulesHost *host);

#ifdef __cplusplus
}
#endif

#endif
