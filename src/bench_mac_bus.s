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

; The sliced comparison can specialize one absolute-address term per column.
; The original counted benchmark assembles its original instruction stream.
.macro signed_term col
    .local positive, sign, next, add_high
    .if .defined(UNROLLED_ROW)
        lda a:$0600+col
    .else
        lda a:$0600,x
    .endif
    sta z:$1b
    bpl positive
    lda #$ff
    bra sign
positive:
    lda #0
sign:
    sta z:$1b
    .if col = 0
        ::first_weight_load = *
    .endif
    .if .defined(UNROLLED_ROW)
        lda a:ROW_ADDRESS+col
    .else
        lda a:ROW_ADDRESS,x
    .endif
    sta z:$1c
    rep #$20
    .a16
    lda a:$0012
    clc
    adc z:$34
    sta a:$0012
    sep #$20
    .a8
    bvc next
    bmi add_high
    dec a:$0014
    bra next
add_high:
    inc a:$0014
next:
.endmacro

.proc row
    .a8
    .i16
    .if .defined(UNROLLED_ROW)
        .repeat ::ROW_WIDTH, col
            signed_term col
        .endrepeat
    .else
        ldx #0
term:
        signed_term 0
        inx
        cpx #ROW_WIDTH
        bne term
    .endif
    phk
    pla
    sta a:$0016
    phb
    pla
    sta a:$0017
    jml f:row_return_high
.endproc

.if .defined(LAYOUT_BENCH)
    .assert ROW_ADDRESS >= $8000 .and ROW_ADDRESS+ROW_WIDTH <= $10000, error, "row crosses LoROM window"
    .assert * <= $a000, lderror, "row code exceeds slot"
    row_end = *
    .res $2000-(*-nmi), $ea ; same caller address across variants
.else
    row_end = *
.endif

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
    .if .defined(LAYOUT_BENCH)
        lda #MEMSEL_VALUE
    .else
        lda #1
    .endif
    sta a:$420d
    .if .defined(LAYOUT_BENCH)
        jml f:@caller + CODE_BANK*$10000
    .else
        jml f:@caller+$800000
    .endif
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
    .if .defined(LAYOUT_BENCH)
        jml f:row + KERNEL_BANK*$10000
    .else
        jml f:row + CODE_BANK*$10000
    .endif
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

.if .defined(LAYOUT_BENCH)
row_return_high = reset::row_return + CODE_BANK*$10000
.else
row_return_high = reset::row_return+$800000
.endif
.byte "MAC-ROW-MIRRORS",0
.word first_weight_load
activation: .res ROW_WIDTH
.word row, row_end ; half-open machine-code extent for the matched row
.segment "HEADER"
.byte "PACKED ROW BUS       "
.if .defined(LAYOUT_BENCH)
.byte $20+MEMSEL_VALUE*$10,0,ROM_CAPACITY,0,1,0,0
.else
.byte $30,0,9,0,1,0,0
.endif
.word 0,0
.segment "VECTORS"
.word 0,0,nmi,nmi,nmi,nmi,0,nmi
.word 0,0,nmi,0,nmi,nmi,reset,nmi
