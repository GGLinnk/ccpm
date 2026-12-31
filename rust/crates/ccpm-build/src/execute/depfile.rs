//! Reading the make-style depfiles compilers write.

use std::iter::repeat_n;

/// The prerequisite paths listed in a compiler-emitted `.d` depfile.
///
/// The quoting is that of GNU make, as GCC writes it.
/// A backslash escapes a blank or `#`, `$$` stands for `$`, and any other backslash is literal.
pub(super) fn depfile_prerequisites(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => {
                let mut backslashes = 1;
                while characters.next_if_eq(&'\\').is_some() {
                    backslashes += 1;
                }
                match characters.peek() {
                    // Before a blank, pairs stand for one backslash and an odd one escapes it.
                    Some(&blank @ (' ' | '\t')) => {
                        word.extend(repeat_n('\\', backslashes >> 1));
                        if backslashes & 1 == 1 {
                            word.push(blank);
                            characters.next();
                        }
                    }
                    Some('#') => {
                        word.extend(repeat_n('\\', backslashes - 1));
                        word.push('#');
                        characters.next();
                    }
                    // A backslash ending a line continues the rule.
                    Some('\r' | '\n') => word.extend(repeat_n('\\', backslashes - 1)),
                    _ => word.extend(repeat_n('\\', backslashes)),
                }
            }
            '$' => {
                characters.next_if_eq(&'$');
                word.push('$');
            }
            ' ' | '\t' | '\r' | '\n' => end_word(&mut words, &mut word),
            _ => word.push(character),
        }
    }
    end_word(&mut words, &mut word);
    words
}

/// Keep a finished word of a depfile as a prerequisite, unless it is empty or names a target.
fn end_word(words: &mut Vec<String>, word: &mut String) {
    if !word.is_empty() && !word.ends_with(':') {
        words.push(word.clone());
    }
    word.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_prerequisites_dropping_targets_and_continuations() {
        let depfile = "obj/main.o: source/main.cpp \\\n  include/app.h\ninclude/app.h:\n";
        let prerequisites = depfile_prerequisites(depfile);
        assert_eq!(prerequisites, ["source/main.cpp", "include/app.h"]);
    }

    #[test]
    fn reads_the_quoting_the_compiler_writes() {
        let depfile = "C:\\obj\\a\\ b.o: C:\\src\\a\\ b.c \\\r\n  inc/cost$$.h inc/\\#1.h dir\\\\\\ name.h\r\n";
        assert_eq!(
            depfile_prerequisites(depfile),
            ["C:\\src\\a b.c", "inc/cost$.h", "inc/#1.h", "dir\\ name.h"],
        );
    }
}
