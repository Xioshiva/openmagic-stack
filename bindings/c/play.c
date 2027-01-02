/* Plays a game with the C library: the first option of every decision against the bot.
 *
 *     cargo build --release -p rules-ffi
 *     cc bindings/c/play.c -Icrates/ffi/include -Ltarget/release -lrules -o play
 *     LD_LIBRARY_PATH=target/release ./play
 *
 * C has no JSON of its own, so this looks for numbers in the text. Use a JSON library
 * in your program.
 */
#include "rules.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The number after the last `"name":` of an answer, or -1. */
static long number(const char *answer, const char *name) {
    char key[64];
    const char *found = NULL;
    snprintf(key, sizeof key, "\"%s\":", name);
    for (const char *at = answer; (at = strstr(at, key)); at += strlen(key)) found = at + strlen(key);
    return found && *found >= '0' && *found <= '9' ? strtol(found, NULL, 10) : -1;
}

/* Sends a request and prints an error, if it is one. */
static char *ask(RulesHost *host, const char *request) {
    char *answer = rules_handle(host, request);
    if (strstr(answer, "\"type\":\"error\"")) fprintf(stderr, "%s\n", answer);
    return answer;
}

int main(void) {
    RulesHost *host = rules_new();
    if (!host) return 1;
    char *answer = ask(host, "{\"type\": \"start\", \"seed\": 1, \"seats\": ["
                             "{\"deck\": \"red-green\"}, {\"deck\": \"white-black-blue\", \"bot\": \"rules\"}]}");
    long game = number(answer, "game");
    rules_free_text(answer);

    char request[160];
    snprintf(request, sizeof request, "{\"type\": \"look\", \"game\": %ld, \"seat\": 0}", game);
    answer = ask(host, request);
    int choices = 0;
    while (strstr(answer, "\"options\":")) {
        snprintf(request, sizeof request,
                 "{\"type\": \"choose\", \"game\": %ld, \"seat\": 0, \"option\": 0, \"revision\": %ld, \"seen\": %ld}",
                 game, number(answer, "revision"), number(answer, "seen"));
        rules_free_text(answer);
        answer = ask(host, request);
        choices++;
    }
    const char *result = strstr(answer, "\"result\":");
    printf("After %d choices: %.60s\n", choices, result ? result : answer);
    rules_free_text(answer);
    rules_free(host);
    return result ? 0 : 1;
}
