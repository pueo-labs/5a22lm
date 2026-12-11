; A prompt in ROM is the input to this first picture-model cartridge.
; Shared signed rows decide the two palette bits of each picture cell.
.p816
.smart
.include "hw.inc"
.include "picture_size.inc"
P = $20
N = $22
PREV = $24
SUM = $26
ZERO_POINT = $28
CUSTOM_TILE = $2a
DEST = $2c
FEATURES = $0400
CELLS = $0500
MAP = $0800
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
    phk
    plb
    sep #$20
    .a8
    lda #$8f
    sta INIDISP
    stz NMITIMEN
    stz HDMAEN
    stz a:$0010
    stz a:PREV
    ldx #0
    stz a:FEATURES
@encode:
    lda prompt,x
    beq @ready
    cmp #'A'
    bcc @byte
    cmp #'Z'+1
    bcs @byte
    ora #$20
@byte:
    sta a:SUM
    lda a:PREV
    asl a
    clc
    adc a:PREV
    eor a:SUM
    and #63
    sta a:FEATURES+1,x
    lda a:SUM
    sta a:PREV
    inx
    bra @encode
@ready:
    inx
    stx a:N
    rep #$20
    .a16
    txa
    xba
    lsr a
    sta a:ZERO_POINT
    lda #weights
    sta a:P
    stz a:DEST
@predict:
    jsr dot
    ldx a:DEST
    sep #$20
    .a8
    sta a:$0600,x
    rep #$20
    .a16
    inc a:DEST
    lda a:DEST
    cmp #PICTURE_ROWS
    bne @predict
    ldx #0
    stz a:DEST
@cell:
    lda slots,x
    and #255
    tay
    lda a:$0600,y
    and #1
    sta a:CUSTOM_TILE
    inx
    lda slots,x
    and #255
    tay
    lda a:$0600,y
    and #1
    asl a
    ora a:CUSTOM_TILE
    ldy a:DEST
    sep #$20
    .a8
    sta a:CELLS,y
    rep #$20
    .a16
    inc a:DEST
    inx
    cpx #384
    bne @cell
    ldx #0
@clear:
    stz a:MAP,x
    inx
    inx
    cpx #2048
    bne @clear
    ldx #0
    ldy #128
@place:
    lda a:CELLS,x
    and #3
    sta a:MAP,y
    sta a:MAP+2,y
    sta a:MAP+64,y
    sta a:MAP+66,y
    iny
    iny
    iny
    iny
    inx
    txa
    and #15
    bne @next
    tya
    clc
    adc #64
    tay
@next:
    cpx #192
    bne @place
    sep #$20
    .a8
    stz BGMODE
    stz BG1SC
    lda #1
    sta BG12NBA
    sta TM
    stz TS
    stz SETINI
    stz MOSAIC
    stz CGWSEL
    stz CGADSUB
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    stz BG1VOFS
    stz CGADD
    ldx #0
@colors:
    lda palette,x
    sta CGDATA
    inx
    cpx #8
    bne @colors
    lda #$80
    sta VMAIN
    ldx #$1000
    stx VMADD
    ldx #0
@tiles:
    lda patterns,x
    sta VMDATAL
    inx
    lda patterns,x
    sta a:$2119
    inx
    cpx #64
    bne @tiles
    ldx #0
    stx VMADD
@map:
    lda a:MAP,x
    sta VMDATAL
    inx
    lda a:MAP,x
    sta a:$2119
    inx
    cpx #2048
    bne @map
    lda #$0f
    sta INIDISP
    lda #1
    sta a:$0010
@done:
    bra @done
.endproc
.proc dot
    .a16
    .i16
    stz a:SUM
    ldx #0
@term:
    lda a:FEATURES,x
    and #63
    tay
    lda (P),y
    and #255
    clc
    adc a:SUM
    sta a:SUM
    inx
    cpx a:N
    bne @term
    lda a:P
    clc
    adc #64
    sta a:P
    lda a:SUM
    cmp a:ZERO_POINT
    lda #0
    rol a
    rts
.endproc
rti_stub: rti
palette: .word $571c,$3e5b,$35ac,$18c7
patterns:
.repeat 4,C
    .repeat 8
        .byte (C & 1)*255, (C >> 1)*255
    .endrepeat
.endrepeat
.byte "TOKENS4SNES-PICTURE",0
prompt: .res 65
slots: .res 384
weights: .res PICTURE_ROWS*64
.byte 0
.segment "HEADER"
.byte "PICTURE LETTERS      "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
