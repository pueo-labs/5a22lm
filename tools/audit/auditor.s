; 5a22lm language-rule auditor (65816).
;
; The rules enforced on this tree:
;   R1  Cart source ends in .s or .inc.
;   R2  No .import, .importzp, .autoimport, .forceimport, or .macpack.
;   R3  .incbin only from tables/, and the path contains no "..".
;       .include has no ".." and is not absolute, so it stays in the tree.
;   R4  No SA-1 ($2200-$23FF) or Super FX ($3000-$34FF) operands.
;   R5  No tracked weight or ROM image (.bin .pt .gguf .sfc .smc .nes .rom).
;   R6  Every cart .s file selects the 65816 (.p816 or .setcpu "65816").
;
; sim65 cannot run this CPU. Wave 2 executes the same rules in the Rust
; CLI and assembles this file so the 65816 statement stays buildable.
; Wave 5 runs this binary under the pinned headless emulator (decision D14).
; Comments after ';' are not operands. The Rust scanner uses that same cut.

.p816
.smart

.segment "CODE"

; Entry point reserved for the Wave 5 harness. A and X are 8-bit on entry.
; The harness passes a pointer later; until then the routine only returns 0.
.proc audit_entry
    lda #$00
    rts
.endproc
