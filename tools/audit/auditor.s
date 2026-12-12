; Tokens4SNES language-rule auditor (65816).
;
; The rules enforced on this tree:
;   R1  CPU source ends in .s or .inc. Rust separately checks src/audio/*.spcasm.
;   R2  No .import, .importzp, .autoimport, .forceimport, or .macpack.
;   R3  .incbin is a quoted tables/ path with no ".." and no backslash.
;       .include is a quoted path with no "..", no backslash, and not absolute.
;   R4  No SA-1 ($2200-$23FF) or Super FX ($3000-$34FF) operands.
;       A leading zero, an underscore, or a literal expression does not
;       hide that address. A character constant is a literal.
;       A same-file .define, equate, or .set of a literal is folded too.
;       A name assigned again, or .undef, is rejected. A .charmap applies
;       from that line on. A same-directory quoted include is folded in order.
;       A .repeat index is tried when the count is a literal up to 4096.
;       A wider count that uses the index is rejected.
;       A .macro, .mac, or parenthesized .define argument is substituted
;       from the call. .ident of a literal name, .concat, or .sprintf is
;       folded. A sprintf field wider than 64 is rejected.
;       A comparison, .and, .or, .xor, &&, ||, or .not is folded.
;       .hiword and .loword fold. .defined and .def are 1 after the
;       symbol's line, and a label on that line counts. .const is 1 for
;       a constant. .sizeof of an earlier .byte, .byt, .word, .dbyt, or
;       .res is that many bytes. A struct's size is the sum of its fields.
;       A union's size is the widest field. .org changes the offset and
;       not the size. .tag uses that size. A field's .sizeof is the
;       field's width. .blank and .tcount fold.
;       .strlen is the byte count of one string. .strat is the byte at
;       an index, read through the current .charmap. .left, .right, and
;       .mid fold when the slice is one constant. .definedmacro is 1
;       after .endmacro or .endmac, and 0 after .delmacro. A .macro line
;       in a body is text. .if, .else, .elseif, and .repeat decide
;       whether the macro is defined. .match compares token types.
;       .xmatch also compares values, after .concat, .ident, or .left
;       splices. .max and .min fold two constants. .string is the decimal
;       of a constant, or the spelling of one name. A name with a letter
;       is rejected inside .xmatch and .strat.
;       .ismnemonic and .ismnem are 1 when the name is a mnemonic for the
;       CPU selected so far. This ca65 reports .ismnemonic(adc) as 0.
;       .p816 and .setcpu "65816" select the 65816 set. A macro that
;       changes the CPU is applied as the body is scanned.
;       .referenced and .ref are 1 after a use of that symbol. A label,
;       the left side of an equate, .defined, .sizeof, .ifdef, and the
;       check itself are not uses. .ifconst, .ifnconst, .export,
;       .constructor, .destructor, and .interruptor are uses. A macro
;       body counts when it is scanned. A dead .if or .repeat does not.
;       .asize and .isize are 8 or 16. .a8, .a16, .i8, and .i16 set
;       them in 65816 mode. .smart makes rep and sep do the same.
;       Bit 5 is the accumulator and bit 4 is the index. A 6502 line
;       reads 8 and keeps the 65816 width. An uncertain arm rejects a
;       width it could change. A .byte, .byt, .word, .addr, .dbyt,
;       .faraddr, or .dword is read as 65816 code from its first byte.
;       An absolute or long operand of that instruction is rejected
;       when the address is in the window. A later byte in the same
;       directive is not read as an instruction. A long address uses
;       all 24 bits.
;       $7E3000 is a different bank and is not this window.
;   R5  No tracked weight or ROM image (.bin .pt .gguf .sfc .smc .nes .rom).
;   R6  Every cart .s file selects the 65816 (.p816 or .setcpu "65816").
;
; The native filename pass consumes length-prefixed ASCII basenames.
; The Rust scanner still owns source parsing and Unicode path handling.
.p816
.smart
.segment "CODE"
CURSOR = $20
COUNT = $22
NAME_END = $24
SUFFIX_START = $26
NAME = $0400
RESULT = $0800

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    lda #0
    tcd
    phk
    plb
    stz a:COUNT
    stz a:CURSOR
    sep #$20
    .a8
    stz a:$0010
@record:
    ldx a:CURSOR
    lda names,x
    beq @done
    rep #$20
    .a16
    and #255
    sta a:NAME_END
    inx
    ldy #0
    sep #$20
    .a8
@copy:
    lda names,x
    sta a:NAME,y
    inx
    iny
    cpy a:NAME_END
    bne @copy
    stx a:CURSOR
    jsr audit_entry
    ldx a:COUNT
    sta a:RESULT,x
    inx
    stx a:COUNT
    bra @record
@done:
    lda #1
    sta a:$0010
@idle:
    bra @idle
.endproc

; Entry A8, X/Y16. NAME holds one basename, Y its byte length.
; Return 1 for a forbidden extension, 0 for other names.
.proc audit_entry
    .a8
    .i16
@trim:
    cpy #0
    beq @allow
    dey
    lda a:NAME,y
    cmp #'.'
    beq @trim
    cmp #' '
    beq @trim
    cmp #9
    bcc @end
    cmp #14
    bcc @trim
@end:
    iny
    sty a:NAME_END
@dot:
    dey
    lda a:NAME,y
    cmp #'.'
    beq @suffix
    cpy #0
    bne @dot
@allow:
    lda #0
    rts
@suffix:
    iny
    sty a:SUFFIX_START
    ldx #0
@candidate:
    ldy a:SUFFIX_START
    lda forbidden,x
    beq @allow
@letter:
    cpy a:NAME_END
    beq @finished
    lda a:NAME,y
    cmp #32
    bcc @finished
    cmp #127
    beq @finished
    cmp #'A'
    bcc @match
    cmp #'Z'+1
    bcs @match
    ora #32
@match:
    cmp forbidden,x
    bne @skip
    inx
    iny
    bra @letter
@finished:
    lda forbidden,x
    bne @skip
    lda #1
    rts
@skip:
    lda forbidden,x
    inx
    cmp #0
    bne @skip
    bra @candidate
.endproc

forbidden:
.byte "bin",0,"pt",0,"gguf",0,"safetensors",0,"nes",0,"fds",0,"rom",0
.byte "unf",0,"dsk",0,"sav",0,"sfc",0,"smc",0,"gb",0,"gbc",0,"ppm",0
.byte 0
.byte "T4-NATIVE-NAMES",0
names: .res 16384
rti_stub: rti
.segment "HEADER"
.byte "T4 NATIVE NAME AUDIT "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
