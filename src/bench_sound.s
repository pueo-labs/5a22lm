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
    phk
    plb
    sep #$20
    .a8
    lda #$80
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
.ifdef VOICE_PORTRAIT
    jsr portrait_init
.else
    jsr station_screen
.endif
    ; A button held through power-on is not a press until it is released.
    lda #$ff
    sta a:$12
    sta a:$13
    stz a:$14
    stz a:$15
.ifndef VOICE_PORTRAIT
    stz a:$17
.endif
    jsr install_station_audio
    beq @silent
    sta a:$16
    lda #$a5
    sta a:$14
    lda #1
    sta NMITIMEN
.ifndef VOICE_PORTRAIT
    lda #0
    jsr station_state
.endif
@silent:
.ifndef VOICE_PORTRAIT
    lda #$0f
    sta INIDISP
.endif
@active:
    lda a:$4212
    bmi @active
@vb:
    lda a:$4212
    bpl @vb
@busy:
    lda a:$4212
    bpl @active
    and #1
    beq @busy
@pad:
    lda a:$4212
    and #1
    bne @pad
.ifdef VOICE_PORTRAIT
    jsr portrait_poll
.endif
    lda a:$2140
    cmp a:$16
    bne @active
    sta a:$15
    rep #$20
    .a16
    lda a:$12
    eor #$ffff
    and a:$4218
    tax
    lda a:$4218
    sta a:$12
    txa
    bit #$8000
    bne @mute
    bit #$0080
    bne @low
    bit #$0040
    beq @nothing
    lda #2
    bra @event
@low:
    lda #1
    bra @event
@mute:
    lda #0
@event:
    sep #$20
    .a8
    sta a:$2141
    sta a:$17
    inc a:$16
    lda a:$16
    sta a:$2140
.ifndef VOICE_PORTRAIT
    ; Still inside VBlank: the auto-read just finished. One short row.
    lda a:$17
    jsr station_state
.endif
    bra @active
@nothing:
    sep #$20
    .a8
    bra @active
.endproc
rti_stub: rti

.ifndef VOICE_PORTRAIT
; A plain Mode 0 legend for the stock diagnostic: a slate field, cream ink
; and an amber status line. The host fills the capitals after the marker.
.proc station_screen
    .a8
    .i16
    stz HDMAEN
    stz BGMODE
    stz MOSAIC
    stz TS
    stz TMW
    stz SETINI
    stz CGWSEL
    stz CGADSUB
    lda #1
    sta TM
    sta BG12NBA
    stz BG1SC
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    stz BG1VOFS
    stz CGADD
    ldx #0
@color:
    lda station_colors,x
    sta CGDATA
    inx
    cpx #12
    bne @color
    lda #$80
    sta VMAIN
    ldx #0
    stx VMADD
    ldx #1024
@clear:
    stz VMDATAL
    stz a:$2119
    dex
    bne @clear
    ldx #$1000
    stx VMADD
    ldx #0
@font:
    lda station_font,x
    sta VMDATAL
    stz a:$2119
    inx
    cpx #27*8
    bne @font
    ldx #0
@line:
    rep #$20
    .a16
    lda station_lines,x
    beq @done
    sta VMADD
    lda station_lines+2,x
    phx
    tax
    ldy #0
    jsr station_print
    plx
    inx
    inx
    inx
    inx
    sep #$20
    .a8
    bra @line
@done:
    sep #$20
    .a8
    ldx #STATE_ROW
    stx VMADD
    ldx #not_ready
    ldy #$0400
    jmp station_print
.endproc

; A selects the tone state shown on the amber row: 0 off, 1 low, 2 high.
.proc station_state
    .a8
    .i16
    rep #$20
    .a16
    and #3
    asl a
    tax
    lda station_states,x
    tax
    lda #STATE_ROW
    sta VMADD
    ldy #$0400
    sep #$20
    .a8
.endproc
; Fall through. X is the text, Y the tilemap high byte, VMADD the cell.
.proc station_print
    .a8
    .i16
    sep #$20
@char:
    lda a:0,x
    beq @done
    cmp #'A'
    bcs @letter
    lda #0
    bra @put
@letter:
    sec
    sbc #'A'-1
@put:
    sta VMDATAL
    rep #$20
    .a16
    tya
    sep #$20
    .a8
    xba
    sta a:$2119
    inx
    bra @char
@done:
    rts
.endproc

STATE_ROW = 16*32+2
station_colors: .word $1cc6,$6f9e,0,0,$1cc6,$1a9c
station_lines:
    .word 4*32+2, title
    .word 8*32+2, low_key
    .word 10*32+2, high_key
    .word 12*32+2, mute_key
    .word 0
title: .asciiz "STATION SOUND CHECK"
low_key: .asciiz "A   LOW TONE"
high_key: .asciiz "X   HIGH TONE"
mute_key: .asciiz "B   MUTE"
station_states: .word tone_off, tone_low, tone_high
; Each state is as long as the not-ready line it replaces.
tone_off: .asciiz "TONE   OFF         "
tone_low: .asciiz "TONE   LOW         "
tone_high: .asciiz "TONE   HIGH        "
not_ready: .asciiz "NO SOUND CHIP REPLY"
.byte "STATION-FONT",0
station_font: .res 27*8
.endif
.include "station_audio.inc"
.ifdef VOICE_PORTRAIT
.include "voice_portrait.inc"
.endif
.segment "HEADER"
.ifdef VOICE_PORTRAIT
.byte "CAPE ORION VOICE     "
.else
.byte "STATION SOUND CHECK  "
.endif
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
