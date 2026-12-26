/* Undoes the filter on the payload of Microsoft's (Omaha's) installer: five sizes, then four streams. */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
typedef uint8_t u8; typedef uint32_t u32;
int main(int n, char **a) {
  FILE *f = fopen(a[1], "rb"); fseek(f, 0, SEEK_END); long len = ftell(f); rewind(f);
  u8 *in = malloc(len); if (fread(in, 1, len, f) != (size_t)len) return 1;
  u32 s[5]; memcpy(s, in, 20);
  for (int i = 0; i < 5; i++) fprintf(stderr, "%u ", s[i]); fprintf(stderr, "of %ld\n", len);
  int head = (long)20 + s[1] + s[2] + s[3] + s[4] == len ? 20 : 16;
  u8 *b0 = in + head, *b1 = b0 + s[1], *b2 = b1 + s[2], *b3 = b2 + s[3], *end = in + len;
  u32 size = s[0], at = 0, from = 0; u8 *out = malloc(size), prev = 0;
  uint16_t p[258]; for (int i = 0; i < 258; i++) p[i] = 1024;
  u32 code = 0, range = 0xFFFFFFFF; for (int i = 0; i < 5; i++) code = code << 8 | *b3++;
#define NORM if (range < 1u << 24) { range <<= 8; code = code << 8 | (b3 < end ? *b3++ : 0); }
  for (;;) {
    u32 limit = s[1] - from < size - at ? s[1] - from : size - at;
    while (limit) {
      u8 b = b0[from]; out[at++] = b;
      if ((b & 0xFE) == 0xE8 || (prev == 0x0F && (b & 0xF0) == 0x80)) break;
      from++; prev = b; limit--;
    }
    if (!limit || at == size) break;
    u8 b = b0[from++]; uint16_t *q = b == 0xE8 ? p + prev : b == 0xE9 ? p + 256 : p + 257;
    u32 bound = (range >> 11) * *q;
    if (code < bound) { range = bound; *q += (2048 - *q) >> 5; NORM prev = b; }
    else {
      range -= bound; code -= bound; *q -= *q >> 5; NORM
      u8 **v = b == 0xE8 ? &b1 : &b2;
      u32 d = ((u32)(*v)[0] << 24 | (*v)[1] << 16 | (*v)[2] << 8 | (*v)[3]) - (at + 4); *v += 4;
      for (int i = 0; i < 4 && at < size; i++) { prev = d >> 8 * i; out[at++] = prev; }
    }
  }
  fprintf(stderr, "%u of %u\n", at, size);
  FILE *o = fopen(a[2], "wb"); fwrite(out, 1, at, o); return fclose(o) || at != size;
}
