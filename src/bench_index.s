; Native A is 8-bit throughout the measured interval. Entry addresses and
; instruction lengths are the same in all four builds.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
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
    sep #$20
    .a8
    phk
    plb
    stz NMITIMEN
    stz a:$420c
    lda #$80
    sta a:$2100
    ppu_quiet
    sta a:$4201
    lda #$55
    sta a:$07ff
    lda #$aa
    sta a:$0800
    ldx #620
@delay:
    dex
    bne @delay
.ifdef CROSS_PAGE
    ldx #2
.else
    ldx #1
.endif
.ifdef INDEX_8
    sep #$10
.else
    rep #$10
.endif
    lda a:$213f
    lda a:$2137
    lda a:$213c
    sta a:$0030
    lda a:$213c
    sta a:$0031
    lda a:$213d
    sta a:$0032
    lda a:$213d
    sta a:$0033
    .repeat 1024
        lda a:$07fe,x
    .endrepeat
    sta a:$0040
    lda a:$2137
    lda a:$213c
    sta a:$0034
    lda a:$213c
    sta a:$0035
    lda a:$213d
    sta a:$0036
    lda a:$213d
    sta a:$0037
    lda a:$213f
    sta a:$0038
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc
rti_stub: rti
.byte "5A22-INDEX", 0
.segment "HEADER"
.byte "INDEX READ TIMING    "
.byte $20,$00,$05,$00,$01,$00,$00
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
