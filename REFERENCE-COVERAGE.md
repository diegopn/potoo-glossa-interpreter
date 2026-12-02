# Glossa language coverage

## Reference

- [Official senior-high-school Informatics textbook](https://ebooks.edu.gr/ebooks/v/html/8547/2718/Pliroforiki_G-Lykeiou_html-empl/), especially chapters 7–10 on programming basics, selection and repetition, arrays, and subprograms.

The textbook describes ΓΛΩΣΣΑ as a curriculum language rather than a single official software product. Its selection chapter says a case may contain values or a range, but does not give an unambiguous range spelling. This implementation accepts both `ΠΕΡΙΠΤΩΣΗ ΑΠΟ start ΜΕΧΡΙ end` and the `start..end` shorthand.

## Implemented language forms

| Area | Coverage |
| --- | --- |
| Program structure | `ΠΡΟΓΡΑΜΜΑ`, optional `ΣΤΑΘΕΡΕΣ` and `ΜΕΤΑΒΛΗΤΕΣ` sections, `ΑΡΧΗ`, `ΤΕΛΟΣ_ΠΡΟΓΡΑΜΜΑΤΟΣ`, followed by procedures and functions. |
| Scalar types | `ΑΚΕΡΑΙΕΣ`, `ΠΡΑΓΜΑΤΙΚΕΣ`, `ΧΑΡΑΚΤΗΡΕΣ`, and `ΛΟΓΙΚΕΣ`; values retain their declared type and must be initialized before reading. |
| Constants | Immutable integer, real, character, and logical literal values in the main program and subprogram declaration sections. |
| Arrays | Fixed-size, one-based, one- or multi-dimensional arrays; extents may use positive integer literals or integer constants. Array parameters require matching type and dimensions. |
| Expressions | Parentheses, unary signs, decimal-point and contextually unambiguous decimal-comma literals, arithmetic operators, `DIV`, `MOD`, exponentiation, comparisons, `ΟΧΙ`, `ΚΑΙ`, `Ή`, and built-in functions. `ΚΑΙ` and `Ή` short-circuit; operators at the same arithmetic precedence level evaluate left to right. |
| Built-in functions | `ΗΜ`, `ΣΥΝ`, `ΕΦ`, `Τ_Ρ`, `ΛΟΓ`, `Ε`, `Α_Μ`, and `Α_Τ`. `ΛΟΓ` is the natural logarithm; `Α_Μ` truncates toward zero. |
| Assignment | `<-` with a value of the declared variable type. Constants cannot be assigned. |
| Input and output | `ΔΙΑΒΑΣΕ` and `ΓΡΑΨΕ`, routed through the public host interface. |
| Selection | `ΑΝ`, `ΑΛΛΙΩΣ_ΑΝ`, `ΑΛΛΙΩΣ`, `ΤΕΛΟΣ_ΑΝ`; and `ΕΠΙΛΕΞΕ`, `ΠΕΡΙΠΤΩΣΗ` with one or more discrete values, inclusive ranges, optional `ΠΕΡΙΠΤΩΣΗ ΑΛΛΙΩΣ`, and `ΤΕΛΟΣ_ΕΠΙΛΟΓΩΝ`. |
| Repetition | `ΟΣΟ ... ΕΠΑΝΑΛΑΒΕ`, `ΑΡΧΗ_ΕΠΑΝΑΛΗΨΗΣ ... ΜΕΧΡΙΣ_ΟΤΟΥ`, and inclusive integer `ΓΙΑ ... ΑΠΟ ... ΜΕΧΡΙ ... ΜΕ_ΒΗΜΑ`. |
| Procedures | `ΔΙΑΔΙΚΑΣΙΑ` definitions and `ΚΑΛΕΣΕ` calls, including recursive calls, local variables, constants, scalar parameters, and whole-array parameters. Variable arguments are copied in and their final values are copied back. |
| Functions | Typed `ΣΥΝΑΡΤΗΣΗ` definitions, expression calls, local variables and constants, scalar or array input parameters, recursion, and result assignment to the function's own name. Function arguments are copied in. |
| Scope | Subprogram variables and parameters are local to each invocation. Main-program variables are not visible inside subprograms; main-program constants are available throughout. |

## Runtime conventions and limits

- Trigonometric functions use radians. The textbook lists these functions without defining angle units, so radians are an implementation convention.
- Subprogram scalar arguments must match the formal parameter type. Whole-array arguments must match both element type and declared dimensions.
- A procedure copies a variable, indexed element, or whole array argument back after a successful call. Other argument expressions are input-only.
- The console host reads one line for each `ΔΙΑΒΑΣΕ`; when an instruction has several targets, it splits that line on whitespace. `ΓΡΑΨΕ` joins values with spaces and appends a newline. Other hosts may choose different input and output behavior.
- Counted-loop bounds and step are evaluated once before the loop. The control variable retains its last executed value; these details are implementation conventions where the textbook does not define them.
- The parser limits nested blocks and expressions to 256 levels. Execution limits active recursive calls to 256 and total steps and live scalar/array cells to one million.
- Third-party simulator syntax and behavior outside the selected textbook are not claimed as compatible.
