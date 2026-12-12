; T0 kernel bench. No model and no ROM bank map.
;
; Direct page stays at $0000. The CRC and LFSR words are hot vectors, so this
; bench does not move D to $2100. That is not a change to optimization rule 8.
; Results are little-endian words at WRAM $0400. $0010 = 1 means done.

.p816
.smart
.include "hw.inc"

.segment "CODE"

.proc rti_stub
    rti
.endproc

; Enter with A 16-bit and X 8-bit. The word in A is stored and the cursor moves.
.proc store16
    .a16
    .i8
    ldx a:$0018
    sta a:$0400, x
    inx
    inx
    txa
    sep #$20
    .a8
    sta a:$0018
    rts
.endproc

.proc crc_init
    .a8
    .i8
    rep #$20
    .a16
    lda #$ffff
    sta a:$0000
    sep #$20
    .a8
    rts
.endproc

; Byte is in the low half of A. X is preserved. Y is the bit counter.
.proc crc_byte
    .a8
    .i8
    rep #$20
    .a16
    and #$00ff
    xba
    eor a:$0000
    ldy #8
bitloop:
    asl a
    bcc noxor
    eor #$1021
noxor:
    dey
    bne bitloop
    sta a:$0000
    sep #$20
    .a8
    rts
.endproc

.proc lfsr_step
    .a8
    .i8
    rep #$20
    .a16
    lda a:$0002
    bne nonzero
    lda #$ace1
nonzero:
    lsr a
    bcc noxor
    eor #$b400
noxor:
    sta a:$0002
    sep #$20
    .a8
    rts
.endproc

.macro crc_run src, len
.local next, done
    jsr crc_init
    ldx #0
next:
    cpx #len
    beq done
    lda src, x
    jsr crc_byte
    inx
    bra next
done:
    rep #$20
    .a16
    lda a:$0000
    jsr store16
    sep #$20
    .a8
.endmacro

.macro lfsr_run seed, steps
.local next, done
    rep #$20
    .a16
    lda #seed
    sta a:$0002
    sep #$20
    .a8
    ldx #0
next:
    cpx #steps
    beq done
    jsr lfsr_step
    inx
    bra next
done:
    rep #$20
    .a16
    lda a:$0002
    jsr store16
    sep #$20
    .a8
.endmacro

; Strict greater-than. A tie keeps the lower index.
.macro argmax_case src, count
.local scan, flip, sign, notgreater, store
    rep #$20
    .a16
    lda src
    sta a:$0020
    sep #$20
    .a8
    stz z:$22
    rep #$20
    .a16
    ldy #0
scan:
    iny
    cpy #count
    beq store
    tya
    asl a
    tax
    lda src, x
    pha
    sec
    sbc a:$0020
    beq notgreater
    bvs flip
    bra sign
flip:
    eor #$8000
sign:
    bmi notgreater
    pla
    sta a:$0020
    sep #$20
    .a8
    tya
    sta z:$22
    rep #$20
    .a16
    bra scan
notgreater:
    pla
    bra scan
store:
    sep #$20
    .a8
    lda z:$22
    rep #$20
    .a16
    and #$00ff
    jsr store16
    sep #$20
    .a8
.endmacro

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
    lda #0
    tcd
    sep #$30
    .a8
    .i8
    phk
    plb
    stz a:$0018

    crc_run m_empty, LEN_EMPTY
    crc_run m_zero, LEN_ZERO
    crc_run m_high, LEN_HIGH
    crc_run m_hi, LEN_HI
    crc_run m_seq, LEN_SEQ

    lfsr_run $0000, 1
    lfsr_run $0000, 8
    lfsr_run $0001, 1

    argmax_case v_tie, 4
    argmax_case v_neg, 3
    argmax_case v_one, 1
    argmax_case v_all, 3

    ; Independent emulator controls leave the vector directory intact.
.ifdef T0_WRONG_CRC
    inc a:$0400
.endif
.ifndef T0_MISSING_DONE
    lda #$01
    sta a:$0010
.endif
forever:
    bra forever
.endproc

m_empty:
m_zero:
    .byte $00
m_high:
    .byte $80
m_hi:
    .byte "Hi"
m_seq:
    .byte 0, 1, 2, 3, 4, 5, 6, 7
m_seq_end:

LEN_EMPTY = m_zero - m_empty
LEN_ZERO = m_high - m_zero
LEN_HIGH = m_hi - m_high
LEN_HI = m_seq - m_hi
LEN_SEQ = m_seq_end - m_seq

v_tie:
    .word 1, 4, 4, $fffe
v_neg:
    .word $ff9c, $ffce, $ff38
v_one:
    .word 0
v_all:
    .word 7, 7, 7

marker:
    .byte "TOKENS4SNES-T0KERNEL", 0
    .byte 5
    .word m_empty
    .byte LEN_EMPTY
    .word m_zero
    .byte LEN_ZERO
    .word m_high
    .byte LEN_HIGH
    .word m_hi
    .byte LEN_HI
    .word m_seq
    .byte LEN_SEQ
    .byte 3
    .word $0000
    .byte 1
    .word $0000
    .byte 8
    .word $0001
    .byte 1
    .byte 4
    .word v_tie
    .byte 4
    .word v_neg
    .byte 3
    .word v_one
    .byte 1
    .word v_all
    .byte 3

.segment "HEADER"
title:
    .byte "T0 KERNEL"
    .res 21 - (* - title), $20
    .byte $20, $00, $05, $00, $01, $00, $00
    .word $0000
    .word $0000

.segment "VECTORS"
    .word $0000, $0000
    .word rti_stub, rti_stub, rti_stub, rti_stub
    .word $0000, rti_stub
    .word $0000, $0000
    .word rti_stub, $0000, rti_stub, rti_stub
    .word reset, rti_stub
