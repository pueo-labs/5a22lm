.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
PAD = $12
EPOCH = $16
PICK = $0300
POLICY = $0302
COUNT = $0304
LAST = $0306
CLOCK = $0308
SEEN = $030a
SOUNDING = $030c
UNITS = $0320
TICKS = $0330
TIMES = $0340
FONT = PORTRAIT_BYTES/32-30
KANA = FONT+27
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
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta a:PAD
    stz a:PICK
    stz a:POLICY
    stz a:COUNT
    stz a:CLOCK
    stz a:SEEN
    stz a:SOUNDING
    sep #$20
    .a8
    lda #$80
    sta INIDISP
    ppu_quiet
    stz NMITIMEN
    jsr portrait_init
    jsr install_station_audio
    sta a:EPOCH
    lda #$ff
    sta a:LAST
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
@wait:
    lda a:$4212
    and #1
    bne @wait
    jsr portrait_poll
    lda a:$2142
    cmp a:LAST
    beq @pad
    sta a:LAST
    cmp #$ff
    bne @unit
    ; The SPC700 publishes idle after the last phone or a stop. A reading
    ; that was sounding has finished, so the status returns to READY.
    lda a:SOUNDING
    beq @pad
    stz a:SOUNDING
    stz a:SEEN
    bra @pad
@unit:
    ldx a:COUNT
    cpx #4
    bcs @pad
    sta a:UNITS,x
    lda a:$2141
    sta a:TICKS,x
    rep #$20
    .a16
    txa
    asl
    tax
    lda a:CLOCK
    sta a:TIMES,x
    inc a:COUNT
    sep #$20
    .a8
@pad:
    rep #$20
    .a16
    inc a:CLOCK
    lda a:PAD
    eor #$ffff
    and a:$4218
    tax
    lda a:$4218
    sta a:PAD
    txa
    beq @display
    bit #$8000
    bne @stop
    bit #$0300
    beq @play
    ldx #1
    bit #$0200
    beq :+
    ldx #2
:
    txa
    clc
    adc a:PICK
    cmp #3
    bcc :+
    sbc #3
:
    sta a:PICK
@stop:
    stz a:POLICY
    stz a:SOUNDING
    lda #0
    bra @send
@play:
    ldx #1
    bit #$0080
    bne @go
    ldx #2
    bit #$0040
    beq @display
@go:
    stx a:POLICY
    stx a:SOUNDING
    stz a:COUNT
    lda #255
    sta a:LAST
    lda a:PICK
    inc a
    cpx #2
    bne @send
    clc
    adc #3
@send:
    sep #$20
    .a8
    sta a:$2141
    inc a:EPOCH
    lda a:EPOCH
    sta a:$2140
    rep #$20
    .a16
    stz a:SEEN
@display:
    lda a:SEEN
    bne @again
    jsr display
    inc a:SEEN
@again:
    sep #$20
    .a8
    jmp @active
.endproc

.proc display
    .a16
    .i16
    ; Row 24: two adjacent kana, a blank cell and the caption. Row 26: the
    ; status. Row 25 stays blank. VMADD counts 16-bit words.
    sep #$20
    .a8
    lda #<(24*32+2)
    sta VMADD
    lda #$20+>(24*32+2)
    sta VMADD+1
    rep #$20
    .a16
    lda a:PICK
    asl
    asl
    tax
    lda kana,x
    sta VMDATAL
    lda kana+2,x
    sta VMDATAL
    lda a:PICK
    asl
    tax
    lda captions,x
    tax
    jsr line
    sep #$20
    .a8
    lda #<(26*32+2)
    sta VMADD
    lda #$20+>(26*32+2)
    sta VMADD+1
    rep #$20
    .a16
    ldx #ready
    lda a:SOUNDING
    and #$ff
    beq @status
    lda a:POLICY
    asl
    tax
    lda modes,x
    tax
@status:
    jmp line
.endproc

.proc line
    .a16
    .i16
    ldy #0
@loop:
    lda a:0,x
    and #255
    beq @pad
    cmp #' '
    beq @blank
    sec
    sbc #'A'-1
    bra @put
@blank:
    lda #0
@put:
    clc
    adc #FONT
    sta VMDATAL
    inx
    iny
    bra @loop
@pad:
    cpy #20
    bcs @done
    lda #FONT
    sta VMDATAL
    iny
    bra @pad
@done:
    rts
.endproc

kana: .word KANA,KANA+1,KANA+1,KANA+2,KANA+2,KANA+2
captions: .word asa,sama,mama
; Each caption starts with the blank cell after the two kana.
asa: .asciiz " ASA   MORNING"
sama: .asciiz " SAMA  HONORIFIC"
mama: .asciiz " MAMA  AS IS"
modes: .word ready,phone,edge
ready: .asciiz "READY"
phone: .asciiz "PLAYING PHONE ONLY"
edge: .asciiz "PLAYING PHRASE EDGE"
rti_stub: rti
.include "station_audio.inc"
.include "voice_portrait.inc"
.segment "HEADER"
.byte "CAPE ORION KANA LAB  "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
