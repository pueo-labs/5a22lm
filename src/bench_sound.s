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
    stz a:$12
    stz a:$13
    stz a:$14
    stz a:$15
    ; The console's resident IPL accepts a destination, byte sequence
    ; and entry point. Only this project's audio program is uploaded.
@boot:
    lda a:$2140
    cmp #$aa
    bne @boot
    lda a:$2141
    cmp #$bb
    bne @boot
    stz a:$2142
    lda #2
    sta a:$2143
    lda #1
    sta a:$2141
    lda #$cc
    sta a:$2140
@start:
    cmp a:$2140
    bne @start
    ldx #0
@send:
    lda a:apu_image,x
    sta a:$2141
    txa
    sta a:$2140
@echo:
    cmp a:$2140
    bne @echo
    inx
    cpx #281
    bne @send
    stz a:$2142
    lda #2
    sta a:$2143
    stz a:$2141
    txa
    inc a
    sta a:$16
    sta a:$2140
@driver:
    lda a:$2143
    cmp #$a5
    bne @driver
    sta a:$14
    lda #1
    sta NMITIMEN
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
.byte "TOKENS4SNES-AUDIO",0
apu_image: .res 281
.segment "HEADER"
.byte "STATION SOUND CHECK  "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
