; Matrix bench. No model. Three signed PPU multiply forms, width 64 and 172.
;
; Direct page is $2100, so z:$1B is $211B and z:$35 is $2135.
; Latch-chain stores E first and the raw row second. The host subtracts them.
; Textbook and zero-latch store one sum. A good NMI only sets a flag.
; A nonzero byte at $000F makes NMI write $211B, which must change a sum.
; A nonzero byte at $000E takes the FastROM path (bank $80, MEMSEL set).
; FASTPATH builds a second image that always takes that path and does not
; read $000E. It stores the program bank at $0014 before the latches. The
; default image does not write $0014. That image is one reset phase.
; SPIN builds an image that counts down from that value in 16-bit X before
; the first latch, then returns X to 8 bits. The countdown is outside every
; measured span. The default image has no countdown. Each count is one
; start phase. It is not a refresh sweep.
; FIELD builds an image that reads $213F after each latch's four counter
; bytes and stores that byte at $0040 plus the latch address. $0020 lands
; at $0060. $0050 lands at $0090. The default image does not read $213F.
; SNESdev says that read clears the counter latch and the byte selectors,
; so this image's spans are a different harness. It does not correct them.
; $0020 is the opening H/V latch. $0024 is the next latch, with no row between
; them. $0028 through $0048 close the first nine rows, in directory order,
; every four bytes. $004C closes the width-172 zero-latch row. $0050 closes
; the bench. Each latch is H low, H high, V low, V high. The host core reads
; the counters as 0. A zero read is not a duration. The width-172 zero-latch
; row is a counted loop. Its unrolled body does not fit in this 32 KiB bank.
; $0054 is that loop's scratch, past the closing latch. It is not a latch.

.p816
.smart
.include "hw.inc"

.segment "CODE"

.proc rti_stub
    rti
.endproc

.proc nmi
    php
    phd
    phb
    rep #$20
    .a16
    pha
    sep #$30
    .a8
    .i8
    lda a:$000F
    beq @quiet
    lda #$7f
    sta M7A
@quiet:
    lda #$01
    sta a:$0011
    rep #$20
    .a16
    pla
    plb
    pld
    plp
    rti
.endproc

.proc clear_acc
    .a16
    .i8
    lda #$0000
    sep #$20
    .a8
    stz a:$0012
    stz a:$0013
    rep #$20
    .a16
    rts
.endproc

; Y is the byte index into the result table at $0400.
; Stores A, the high byte at $0012, and the fix-up count at $0013.
.proc store_pass
    .a16
    .i8
    sta a:$0400, y
    sep #$20
    .a8
    lda a:$0012
    sta a:$0402, y
    lda a:$0013
    sta a:$0403, y
    rep #$20
    .a16
    rts
.endproc

; Entered with A=16 and V set. Adjusts the high byte from the sign of A.
.proc fix24
    .a16
    .i8
    pha
    sep #$20
    .a8
    xba
    bmi @neg
    dec a:$0012
    bra @join
@neg:
    inc a:$0012
@join:
    inc a:$0013
    rep #$20
    .a16
    pla
    rts
.endproc

; Design B. One byte from each vector. old carries the previous activation.
.macro mac_b waddr, xaddr
.local skip
    ldx waddr
    stx z:$1B
    ldy xaddr
    sty z:$1C
    clc
    adc z:$35
    bvc skip
    jsr fix24
skip:
.endmacro

; Textbook. Sign-extend x into $211B, then the weight into $211C.
; X and Y move the bytes. A stays the running sum.
.macro mac_t xaddr, waddr
.local neg, both, skip
    ldy xaddr
    sty z:$1B
    bmi neg
    ldx #$00
    bra both
neg:
    ldx #$ff
both:
    stx z:$1B
    ldx waddr
    stx z:$1C
    clc
    adc z:$34
    bvc skip
    jsr fix24
skip:
.endmacro

.macro run_latch wlab, xlab, n, ybase
    jsr clear_acc
    ldy xlab + (n - 1)
    sty z:$1C
    .repeat n, i
        mac_b zpad + i, xlab + i
    .endrepeat
    ldy #ybase
    jsr store_pass
    jsr clear_acc
    ldy xlab + (n - 1)
    sty z:$1C
    .repeat n, i
        mac_b wlab + i, xlab + i
    .endrepeat
    ldy #(ybase + 4)
    jsr store_pass
.endmacro

.macro run_text wlab, xlab, n, ybase
    jsr clear_acc
    .repeat n, i
        mac_t xlab + i, wlab + i
    .endrepeat
    ldy #ybase
    jsr store_pass
.endmacro

; Call with A=16 and the index flag set. Y is the low byte of a WRAM address.
; The counter read is the timestamp. The host core returns zeros.
.proc latch_at
    .a16
    .i8
    sep #$20
    .a8
    lda z:$37
    lda z:$3C
    sta a:$0000, y
    lda z:$3C
    sta a:$0001, y
    lda z:$3D
    sta a:$0002, y
    lda z:$3D
    sta a:$0003, y
.ifdef FIELD
    ; $213F is STAT78. The four counter bytes are already stored.
    ; The byte beside the latch is not a counter byte. The host reads it as 0.
    lda z:$3F
    sta a:$0040, y
.endif
    rep #$20
    .a16
    rts
.endproc

; Design A. Words are (junk, W) and (x, 0). X is 16-bit for this row only.
.macro mac_a waddr, xaddr
.local skip
    ldx waddr
    stx z:$1A
    ldy xaddr
    sty z:$1C
    clc
    adc z:$35
    bvc skip
    jsr fix24
skip:
.endmacro

; Width 172, pattern 0, the same ports as mac_a. The unrolled body is
; 172 times 18 bytes, and this bank does not have that much free. The loop
; builds (0, W) and (x, 0) from w172f and x172f, stores them at $211A and
; $211C, and adds $2135. $0054 holds the two words. $0058 holds the index.
; Call with A=16 and the index flag set. Returns the same way. The result
; slot is $0448. The span includes this loop. It is not divided by 172.
.proc zero_172
    .a16
    .i8
    jsr clear_acc
    sep #$20
    .a8
    stz z:$1C
    rep #$20
    .a16
    rep #$10
    .i16
    ldy #$0000
@row:
    pha
    tya
    sta a:$0058
    sep #$20
    .a8
    lda #$00
    sta a:$0054
    lda a:w172f, y
    sta a:$0055
    lda a:x172f, y
    sta a:$0056
    lda #$00
    sta a:$0057
    rep #$20
    .a16
    lda a:$0054
    tax
    lda a:$0056
    tay
    stx z:$1A
    sty z:$1C
    pla
    clc
    adc z:$35
    bvc @keep
    jsr fix24
@keep:
    pha
    ldx a:$0058
    inx
    txa
    tay
    pla
    cpy #172
    bne @row
    sep #$10
    .i8
    ldy #72
    jsr store_pass
    rts
.endproc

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
    ldx #$00ff
    sep #$10
    .i8
    lda #$2100
    tcd
    sep #$20
    .a8
.ifdef FASTPATH
    lda #$01
    sta MEMSEL
    rep #$20
    .a16
    .byte $5c
    .word fast_body
    .byte $80
.else
    lda a:$000E
    beq slow_bank
    lda #$01
    sta MEMSEL
    rep #$20
    .a16
    .byte $5c
    .word fast_body
    .byte $80
slow_bank:
    rep #$20
    .a16
.endif
fast_body:
    phk
    plb
.ifdef FASTPATH
    ; The bank byte is the witness that the jump landed in bank $80.
    ; MEMSEL itself is write-only. This store is before the first latch.
    phb
    sep #$20
    .a8
    pla
    sta a:$0014
    rep #$20
    .a16
.endif
.ifdef SPIN
    ; The first latch is the start phase. X is 8-bit on entry.
    rep #$10
    .i16
    ldx #SPIN
@spin:
    dex
    bne @spin
    sep #$10
    .i8
.endif
    cli

    ; Direct page is $2100, so z:$37 is $2137. The stores are absolute.
    ; A direct-page store would hit the latch. The first pair has no row
    ; between the two counter reads.
    ldy #$20
    jsr latch_at
    ldy #$24
    jsr latch_at

    run_latch w64f, x64f, 64, 0
    ldy #$28
    jsr latch_at
    run_latch w172f, x172f, 172, 8
    ldy #$2c
    jsr latch_at
    run_latch w64a, x64a, 64, 16
    ldy #$30
    jsr latch_at
    run_latch w64n, x64n, 64, 24
    ldy #$34
    jsr latch_at
    run_latch w64z, x64f, 64, 32
    ldy #$38
    jsr latch_at
    run_latch w172s, x172s, 172, 40
    ldy #$3c
    jsr latch_at
    run_text w64f, x64f, 64, 48
    ldy #$40
    jsr latch_at
    run_text w172f, x172f, 172, 56
    ldy #$44
    jsr latch_at

    jsr clear_acc
    sep #$20
    .a8
    stz z:$1C
    rep #$20
    .a16
    rep #$10
    .i16
    .repeat 64, i
        mac_a ww64 + (i * 2), xw64 + (i * 2)
    .endrepeat
    sep #$10
    .i8
    ldy #64
    jsr store_pass
    ldy #$48
    jsr latch_at
    jsr zero_172
    ldy #$4c
    jsr latch_at
    ldy #$50
    jsr latch_at
    sep #$20
    .a8
    lda #$01
    sta a:$0010
forever:
    bra forever
.endproc

zpad:
    .res 172, $00

w64f:
    .repeat 64, i
        .byte (i * 17 + 3) & 255
    .endrepeat
x64f:
    .repeat 64, i
        .byte (i * 29 - 11) & 255
    .endrepeat
w172f:
    .repeat 172, i
        .byte (i * 17 + 3) & 255
    .endrepeat
x172f:
    .repeat 172, i
        .byte (i * 29 - 11) & 255
    .endrepeat
w64a:
    .res 64, 127
x64a:
    .res 64, 127
w64n:
    .res 64, $81
x64n:
    .res 64, 127
w64z:
    .res 64, $00
w172s:
    .repeat 172, i
        .if i = 100
            .byte 1
        .else
            .byte 0
        .endif
    .endrepeat
x172s:
    .repeat 172, i
        .if i = 100
            .byte $fb
        .else
            .byte 0
        .endif
    .endrepeat
ww64:
    .repeat 64, i
        .byte 0
        .byte (i * 17 + 3) & 255
    .endrepeat
xw64:
    .repeat 64, i
        .byte (i * 29 - 11) & 255
        .byte 0
    .endrepeat

marker:
    .byte "TOKENS4SNES-MACBENCH", 0
    .byte 10
    .byte 2, 64, 0
    .byte 2, 172, 0
    .byte 2, 64, 1
    .byte 2, 64, 2
    .byte 2, 64, 3
    .byte 2, 172, 4
    .byte 0, 64, 0
    .byte 0, 172, 0
    .byte 1, 64, 0
    .byte 1, 172, 0

.segment "HEADER"
title:
    .byte "MAC BENCH"
    .res 21 - (* - title), $20
    .byte $20, $00, $05, $00, $01, $00, $00
    .word $0000
    .word $0000

.segment "VECTORS"
    .word $0000, $0000
    .word rti_stub, rti_stub, rti_stub, nmi
    .word $0000, rti_stub
    .word $0000, $0000
    .word rti_stub, $0000, rti_stub, rti_stub
    .word reset, rti_stub
