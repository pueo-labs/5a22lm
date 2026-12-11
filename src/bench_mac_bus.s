; Same textbook row in all four code/data mirror combinations. After reset,
; the common caller and both H/V marks run in the FastROM mirror. Only the JML target bank and
; weight DBR immediate change. The caller retains the 21xx direct page.
.p816
.smart
.include "hw.inc"
.include "mac_bus_input.inc"
.segment "CODE"

.proc nmi
    rep #$20
    .a16
    pha
    sep #$20
    .a8
    lda a:$4210
    rep #$20
    .a16
    inc a:$0020
    pla
    rti
.endproc

.proc mark
    .a8
    .i16
    rep #$20
    .a16
    lda a:$0020
    sta a:$0030,x
    sep #$20
    .a8
    lda a:$213f
    lda a:$2137
    lda a:$213c
    sta a:$0032,x
    lda a:$213c
    and #1
    sta a:$0033,x
    lda a:$213d
    sta a:$0034,x
    lda a:$213d
    and #1
    sta a:$0035,x
    lda a:$213f
    sta a:$0036,x
    rts
.endproc

.proc row
    .a8
    .i16
    ldx #0
term:
    lda a:$0600,x
    sta z:$1b
    bpl @positive
    lda #$ff
    bra @sign
@positive:
    lda #0
@sign:
    sta z:$1b
weight_load:
    lda a:ROW_ADDRESS,x
    sta z:$1c
    rep #$20
    .a16
    lda a:$0012
    clc
    adc z:$34
    sta a:$0012
    sep #$20
    .a8
    bvc @next
    bmi @add_high
    dec a:$0014
    bra @next
@add_high:
    inc a:$0014
@next:
    inx
    cpx #ROW_WIDTH
    bne term
    phk
    pla
    sta a:$0016
    phb
    pla
    sta a:$0017
    jml f:row_return_high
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
    phk
    plb
    lda #$2100
    tcd
    stz a:$0010
    stz a:$0012
    stz a:$0014
    stz a:$0020
    sep #$20
    .a8
    lda #$80
    sta a:$2100
    stz a:$420c
    stz a:$2133
    lda #1
    sta a:$420d
    jml f:@caller+$800000
@caller:
    lda #$80
    sta a:$4200
    ldx #0
@copy:
    lda a:activation,x
    sta a:$0600,x
    inx
    cpx #ROW_WIDTH
    bne @copy
    lda #WEIGHT_BANK
    pha
    plb
    ldx #DELAY
@phase:
    dex
    bne @phase
    ldx #0
    jsr mark
    jml f:row + CODE_BANK*$10000
row_return:
    ldx #8
    jsr mark
    lda a:$0020
    sta a:$0040
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc

row_return_high = reset::row_return+$800000
.byte "MAC-ROW-MIRRORS",0
.word row::weight_load
activation: .res ROW_WIDTH
.word row, reset ; half-open machine-code extent for the matched row
.segment "HEADER"
.byte "PACKED ROW BUS       "
.byte $30,0,9,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,nmi,nmi,nmi,nmi,0,nmi
.word 0,0,nmi,0,nmi,nmi,reset,nmi
