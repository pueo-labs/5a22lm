; Blank SlowROM LoROM. Boots to phosphor green "5A22LM" on black.
; No model, no multiply, no NMI work. Reset still enters emulation mode;
; CLC / XCE switches to native mode and SEP #$30 makes A, X and Y 8-bit
; before any sized store.

.p816
.smart
.include "hw.inc"

.segment "CODE"

.proc rti_stub
    rti
.endproc

.proc reset
    sei
    clc
    xce
    sep #$30
    ldx #$ff
    txs

    lda #$8f
    sta INIDISP
    stz NMITIMEN
    stz MEMSEL

    stz BGMODE
    stz BG1SC
    lda #$01
    sta BG12NBA

    ; Two writes: the scroll registers share the Mode 7 latch.
    stz BG1HOFS
    stz BG1HOFS
    stz BG1VOFS
    stz BG1VOFS

    stz CGADD
    stz CGDATA
    stz CGDATA
    ; Color 1, phosphor green, BGR555: R=3 G=26 B=5 -> $1743.
    lda #$43
    sta CGDATA
    lda #$17
    sta CGDATA

    lda #$80
    sta $2115
    stz VMADD
    stz VMADD+1
    rep #$10
    ldx #$0000
clear_map:
    stz VMDATAL
    stz VMDATAL+1
    inx
    cpx #$0400
    bne clear_map

    lda #$ad
    sta VMADD
    lda #$01
    sta VMADD+1
    ldx #$0000
write_name:
    lda name_tiles,x
    sta VMDATAL
    stz VMDATAL+1
    inx
    cpx #$0006
    bne write_name

    lda #$00
    sta VMADD
    lda #$10
    sta VMADD+1
    ldx #$0000
write_tiles:
    lda tiles,x
    sta VMDATAL
    inx
    lda tiles,x
    sta VMDATAL+1
    inx
    cpx #TILE_BYTES
    bne write_tiles
    sep #$10

    stz TS
    lda #$01
    sta TM
    lda #$0f
    sta INIDISP
forever:
    bra forever
.endproc

; Tile 0 is blank. Then '5','A','2','L','M'. 2bpp, plane 0 holds the glyph.
tiles:
    .repeat 16
        .byte $00
    .endrepeat
    .byte $7e,$00, $40,$00, $40,$00, $7c,$00, $02,$00, $02,$00, $7c,$00, $00,$00
    .byte $38,$00, $44,$00, $44,$00, $7c,$00, $44,$00, $44,$00, $44,$00, $00,$00
    .byte $7c,$00, $04,$00, $04,$00, $7c,$00, $40,$00, $40,$00, $7c,$00, $00,$00
    .byte $40,$00, $40,$00, $40,$00, $40,$00, $40,$00, $40,$00, $7c,$00, $00,$00
    .byte $42,$00, $66,$00, $5a,$00, $42,$00, $42,$00, $42,$00, $42,$00, $00,$00
TILE_BYTES = * - tiles

name_tiles:
    .byte 1, 2, 3, 3, 4, 5

marker:
    .byte "5A22LM-BLANK", 0

.segment "HEADER"
title:
    .byte "5A22LM"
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
