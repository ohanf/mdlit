# An example of mdlit

The following short program illustrates the use of `mdlit`,
a tool for literate programming.
The purpose of the program is to provide a basis for
comparing `WEB` and `mdlit`, so we have used a program that has
been published before;
the text, code, and presentation are taken
from Knuth's *Literate Programming*, Chapter 12.

This adaptation follows the `noweb` version by Norman Ramsey
([wc.nw](../external-sources/wc.nw)), translating its LaTeX and noweb
markup into Markdown and mdlit syntax while keeping the prose,
code, and chunk structure as close to the original as possible.
A few minimal modernizations are made to the C source (such as including
standard `<fcntl.h>`, `<unistd.h>`, and `<stdlib.h>` headers, and using
standard ANSI C function prototypes with explicit return types) so that
the emitted C code compiles cleanly with modern C compilers.

## Counting words

This example, based on a program by Klaus Guntermann and
Joachim Schrod and a program by Silvio Levy and
D. E. Knuth, presents the "word count"
program from Unix, rewritten in `mdlit` to demonstrate
literate programming.
The level of detail in this document is intentionally high, for
didactic purposes; many of the things spelled out here don't need to
be explained in other programs.

The purpose of `wc` is to count lines, words, and/or characters in
a list of files.
The number of lines in a file is the number of newline characters it
contains.
The number of characters is the file length in bytes.
A "word" is a maximal sequence of consecutive characters other than
newline, space, or tab, containing at least one visible ASCII code.
(We assume that the standard ASCII code is in use.)

---

Most literate C programs share a common structure.
It's probably a good idea to state the overall structure explicitly at
the outset, even though the various parts could all be introduced in
chunks named `$[*]` if we wanted to add them piecemeal.

Here, then, is an overview of the file `wc.c` that is defined by
the `mdlit` program `wc.md`:

```c $[*]
@{Header files to include}
@{Definitions}
@{Global variables}
@{Functions}
@{The main program}
```

We must include the standard I/O definitions, since we want to send
formatted output to `stdout` and `stderr`. We also include `<stdlib.h>`,
`<fcntl.h>`, and `<unistd.h>` for standard definitions of `exit`, `open`,
`read`, and `close` required by modern ISO C compilers.

```c ${Header files to include}
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
```

The `status` variable will tell the operating system if the run was
successful or not, and `prog_name` is used in case there's an error
message to be printed.

```c $Definitions
#define OK               0
  /* status code for successful run */
#define usage_error      1
  /* status code for improper syntax */
#define cannot_open_file 2
  /* status code for file access error */
```

```c ${Global variables}
int status = OK;
  /* exit status of command, initially OK */
char *prog_name;
  /* who we are */
```

Now we come to the general layout of the `main`
function. We use modern ANSI C function prototypes rather than
the old K&R style parameter list.

```c ${The main program}
int main(int argc, char **argv)
{
  @{Variables local to main}
  prog_name = argv[0];
  @{Set up option selection}
  @{Process all the files}
  @{Print the grand totals if there were multiple files}
  exit(status);
}
```

If the first argument begins with a `-`, the
user is choosing the desired counts and specifying
the order in which they should be displayed.
Each selection is given by the
initial character (lines, words, or characters).
For example, `-cl` would cause just the
number of characters and the number of lines to
be printed, in that order.

We do not process this string now; we simply remember where it is.
It will be used to control the formatting at output time.

```c ${Variables local to main}
int file_count;
  /* how many files there are */
char *which;
  /* which counts to print */
```

```c ${Set up option selection}
which = "lwc";
  /* if no option is given, print 3 values */
if (argc > 1 && *argv[1] == '-') {
  which = argv[1] + 1;
  argc--;
  argv++;
}
file_count = argc - 1;
```

Now we scan the remaining arguments and try to open a file, if possible.
The file is processed and its statistics are given.
We use a `do ... while` loop because we should read from the standard
input if no file name is given.

```c ${Process all the files}
argc--;
do {
  @{If a file is given, try to open *(++argv); continue if unsuccessful}
  @{Initialize pointers and counters}
  @{Scan file}
  @{Write statistics for file}
  @{Close file}
  @{Update grand totals}
    /* even if there is only one file */
} while (--argc > 0);
```

Here's the code to open the file.  A special trick allows us to handle
input from `stdin` when no name is given.
Recall that the file descriptor to `stdin` is 0; that's what we use
as the default initial value.

```c ${Variables local to main}+
int fd = 0;
  /* file descriptor, initialized to stdin */
```

```c $Definitions+
#define READ_ONLY 0
  /* read access code for system open */
```

```c ${If a file is given, try to open *(++argv); continue if unsuccessful}
if (file_count > 0
&& (fd = open(*(++argv), READ_ONLY)) < 0) {
  fprintf(stderr,
    "%s: cannot open file %s\n",
    prog_name, *argv);
  status |= cannot_open_file;
  file_count--;
  continue;
}
```

```c ${Close file}
close(fd);
```

We will do some homemade buffering in order to speed things up:
Characters will be read into the `buffer` array before we process
them.
To do this we set up appropriate pointers and counters.

```c $Definitions+
#define buf_size BUFSIZ
  /* stdio.h BUFSIZ chosen for efficiency */
```

```c ${Variables local to main}+
char buffer[buf_size];
  /* we read the input into this array */
register char *ptr;
  /* first unprocessed character in buffer */
register char *buf_end;
  /* the first unused position in buffer */
register int c;
  /* current char, or # of chars just read */
int in_word;
  /* are we within a word? */
long word_count, line_count, char_count;
  /* # of words, lines, and chars so far */
```

```c ${Initialize pointers and counters}
ptr = buf_end = buffer;
line_count = word_count = char_count = 0;
in_word = 0;
```

The grand totals must be initialized to zero at the beginning of the
program.
If we made these variables local to `main`, we would have to do this
initialization explicitly; however, C's globals are automatically
zeroed. (Or rather, "statically zeroed.")  (Get it?)

```c ${Global variables}+
long tot_word_count, tot_line_count,
     tot_char_count;
  /* total number of words, lines, chars */
```

The present chunk, which does the counting that is `wc`'s *raison
d'être*, was actually one of the simplest to write.
We look at each character and change state if it begins or ends a word.

```c ${Scan file}
while (1) {
  @{Fill buffer if it is empty; break at end of file}
  c = *ptr++;
  if (c > ' ' && c < 0177) {
    /* visible ASCII codes */
    if (!in_word) {
      word_count++;
      in_word = 1;
    }
    continue;
  }
  if (c == '\n') line_count++;
  else if (c != ' ' && c != '\t') continue;
  in_word = 0;
    /* c is newline, space, or tab */
}
```

Buffered I/O allows us to count the number of characters almost for
free.

```c ${Fill buffer if it is empty; break at end of file}
if (ptr >= buf_end) {
  ptr = buffer;
  c = read(fd, ptr, buf_size);
  if (c <= 0) break;
  char_count += c;
  buf_end = buffer + c;
}
```

It's convenient to output the statistics by defining a new function
`wc_print`; then the same function can be used for the totals.
Additionally we must decide here if we know the name of the file we have
processed or if it was just `stdin`.

```c ${Write statistics for file}
wc_print(which, char_count, word_count,
         line_count);
if (file_count)
  printf(" %s\n", *argv); /* not stdin */
else
  printf("\n");           /* stdin */
```

```c ${Update grand totals}
tot_line_count += line_count;
tot_word_count += word_count;
tot_char_count += char_count;
```

We might as well improve a bit on Unix's `wc` by displaying
the number of files too.

```c ${Print the grand totals if there were multiple files}
if (file_count > 1) {
  wc_print(which, tot_char_count,
           tot_word_count, tot_line_count);
  printf(" total in %d files\n", file_count);
}
```

Here now is the function that prints the values according to the
specified options.
The calling routine is supposed to supply a newline.
If an invalid option character is found we inform the user about proper
usage of the command.
Counts are printed in 8-digit fields so that they will line up in
columns. Note that we define the return type explicitly as `void`.

```c $Definitions+
#define print_count(n) printf("%8ld", n)
```

```c $Functions
void wc_print(char *which, long char_count, long word_count, long line_count)
{
  while (*which)
    switch (*which++) {
      case 'l': print_count(line_count);
        break;
      case 'w': print_count(word_count);
        break;
      case 'c': print_count(char_count);
        break;
      default:
        if ((status & usage_error) == 0) {
          fprintf(stderr,
            "\nUsage: %s [-lwc] [filename ...]\n",
            prog_name);
          status |= usage_error;
        }
    }
}
```

Incidentally, a test of this program against the system `wc`
command on a SPARCstation showed that the "official" `wc` was
slightly slower.
Furthermore, although that `wc` gave an appropriate error message
for the options `-abc`, it made no complaints about the options
`-labc`!
Dare we suggest that the system routine might have been better if its
programmer had used a more literate approach?
