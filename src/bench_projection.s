; Compact textbook PPU dot. The host fills the two contiguous weight
; matrices and their input vectors in the marked payload before reset.
; Copy each vector to WRAM once. Each row returns a signed 24-bit sum.
.p816
.smart
.include "hw.inc"
.segment "CODE"

.proc rti_stub
    rti
.endproc

.macro projection weights, vector, width, result
.local copy, row, term, positive, sign, keep, negative
    .a8
    .i16
    ldy #0
copy:
    lda vector,y
    sta a:$0700,y
    iny
    cpy #width
    bne copy
    ldx #0
    stz a:$0018
    stz a:$0019
row:
    stz a:$0012
    stz a:$0013
    stz a:$0014
    ldy #0
term:
    lda a:$0700,y
    sta z:$1b
    bpl positive
    lda #$ff
    bra sign
positive:
    lda #0
sign:
    sta z:$1b
    lda weights,x
    sta z:$1c
    rep #$20
    .a16
    lda a:$0012
    clc
    adc z:$34
    sta a:$0012
    sep #$20
    .a8
    bvc keep
    ; N after the 16-bit add determines the direction of signed overflow.
    bmi negative
    dec a:$0014
    bra keep
negative:
    inc a:$0014
keep:
    inx
    iny
    cpy #width
    bne term
    ldy a:$0018
    rep #$20
    .a16
    lda a:$0012
    sta result,y
    sep #$20
    .a8
    lda a:$0014
    sta result+2,y
    iny
    iny
    iny
    sty a:$0018
    cpy #64*3
    bne row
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
    lda #$2100
    tcd
    sep #$20
    .a8
.ifdef FASTPATH
    lda #1
    sta MEMSEL
    .byte $5c
    .word body
    .byte $80
.endif
body:
    phk
    plb
    projection wq, xq, 64, $0400
    projection w2, x2, 172, $04c0
    lda #1
    sta a:$0010
done:
    bra done
.endproc

.byte "5A22LM-PROJECTIONS", 0
wq: .res 64*64, 0
xq: .res 64, 0
w2: .res 64*172, 0
x2: .res 172, 0

.segment "HEADER"
.byte "PROJECTION BENCH     "
.ifdef FASTPATH
.byte $30
.else
.byte $20
.endif
.byte $00,$05,$00,$01,$00,$00
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
