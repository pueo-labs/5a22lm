.p816
.smart
.include "hw.inc"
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
    stz NMITIMEN
.ifdef VOICE_PORTRAIT
    jsr portrait_init
.endif
    stz a:$12
    stz a:$13
    stz a:$14
    stz a:$15
    jsr install_station_audio
    beq @silent
    sta a:$16
    lda #$a5
    sta a:$14
    lda #1
    sta NMITIMEN
@silent:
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
    bra @active
@nothing:
    sep #$20
    .a8
    bra @active
.endproc
rti_stub: rti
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
