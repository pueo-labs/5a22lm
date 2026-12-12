; Blank SlowROM LoROM. Boots to "TOKENS4SNES" in cream on a blue field.
; No model, no multiply, no NMI work. Reset still enters emulation mode.
; CLC / XCE switches to native mode. CLD clears decimal mode. The stack is
; set with a 16-bit index, then A, X and Y return to 8 bits before any I/O
; write. Direct page is 0 and the data bank is the program bank.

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
    cld
    ; 16-bit index: TXS writes both stack bytes. $01FF sits above direct page.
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

    stz NMITIMEN
    stz HDMAEN
    lda #$8f
    sta INIDISP
    stz MEMSEL
    lda #$ff
    sta WRIO

    ; OBJ stays out of TM and TS, so OAM is left alone.
    stz OBJSEL
    stz OAMADDL
    stz OAMADDH

    stz BGMODE
    stz MOSAIC
    stz BG1SC
    stz BG2SC
    stz BG3SC
    stz BG4SC
    lda #$01
    sta BG12NBA
    stz BG34NBA

    ; Two writes: the scroll registers share a write-twice latch.
    ; Vertical $FF is the displayed offset 0. BG1 scrolls 4 pixels left
    ; so the eleven title tiles from column 11 sit centered.
    lda #$04
    sta BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    sta BG1VOFS
    stz BG2HOFS
    stz BG2HOFS
    sta BG2VOFS
    sta BG2VOFS
    stz BG3HOFS
    stz BG3HOFS
    sta BG3VOFS
    sta BG3VOFS
    stz BG4HOFS
    stz BG4HOFS
    sta BG4VOFS
    sta BG4VOFS

    lda #$80
    sta VMAIN
    stz M7SEL
    stz M7A
    lda #$01
    sta M7A
    stz M7B
    stz M7B
    stz M7C
    stz M7C
    stz M7D
    lda #$01
    sta M7D
    stz M7X
    stz M7X
    stz M7Y
    stz M7Y

    stz W12SEL
    stz W34SEL
    stz WOBJSEL
    stz WH0
    stz WH1
    stz WH2
    stz WH3
    stz WBGLOG
    stz WOBJLOG

    stz TM
    stz TS
    stz TMW
    stz TSW
    lda #$30
    sta CGWSEL
    stz CGADSUB
    lda #$e0
    sta COLDATA
    stz SETINI

    stz CGADD
    ; Color 0 is the field. BGR555 R=2 G=6 B=14 -> $38C2.
    lda #$c2
    sta CGDATA
    lda #$38
    sta CGDATA
    ; Color 1 is the ink. R=29 G=25 B=16 -> $433D.
    lda #$3d
    sta CGDATA
    lda #$43
    sta CGDATA
    ; Color 2 is the shadow under a stroke. R=0 G=2 B=6 -> $1840.
    lda #$40
    sta CGDATA
    lda #$18
    sta CGDATA
    stz CGDATA
    stz CGDATA

    lda #$80
    sta VMAIN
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

    lda #$ab
    sta VMADD
    lda #$01
    sta VMADD+1
    ldx #$0000
write_name:
    lda name_tiles,x
    sta VMDATAL
    stz VMDATAL+1
    inx
    cpx #NAME_TILES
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

; Tile 0 is blank. Then 'T','O','K','E','N','S','4'. 2bpp.
; Plane 0 is the stroke. Plane 1 is that stroke one row lower, where the stroke is clear.
tiles:
    .repeat 16
        .byte $00
    .endrepeat
    .byte $7c,$00, $10,$6c, $10,$00, $10,$00, $10,$00, $10,$00, $10,$00, $00,$10
    .byte $38,$00, $44,$38, $44,$00, $44,$00, $44,$00, $44,$00, $38,$44, $00,$38
    .byte $44,$00, $48,$04, $50,$08, $60,$10, $50,$20, $48,$10, $44,$08, $00,$44
    .byte $7c,$00, $40,$3c, $40,$00, $78,$00, $40,$38, $40,$00, $7c,$00, $00,$7c
    .byte $44,$00, $64,$00, $54,$20, $4c,$10, $44,$08, $44,$00, $44,$00, $00,$44
    .byte $3c,$00, $40,$3c, $40,$00, $38,$40, $04,$38, $04,$00, $78,$04, $00,$78
    .byte $44,$00, $44,$00, $44,$00, $7c,$00, $04,$78, $04,$00, $04,$00, $00,$04
TILE_BYTES = * - tiles

name_tiles:
    .byte 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 6
NAME_TILES = * - name_tiles

marker:
    .byte "TOKENS4SNES-BLANK", 0

.segment "HEADER"
title:
    .byte "TOKENS4SNES"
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
