.ifndef APU_IMAGE_BYTES
APU_IMAGE_BYTES = 281
.endif
; Caller sets A8, XY16 and DB to the program bank. A returns the initial
; mailbox epoch or zero if the IPL or driver failed to acknowledge.
.proc install_station_audio
    .a8
    .i16
    ; The console's resident IPL accepts a destination, byte sequence
    ; and entry point. Only this project's audio program is uploaded.
    ldy #0
@boot:
    dey
    beq @failed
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
    ldy #0
@start:
    dey
    beq @failed
    cmp a:$2140
    bne @start
    ldx #0
@send:
    lda a:apu_image,x
    sta a:$2141
    txa
    sta a:$2140
    ldy #0
@echo:
    dey
    beq @failed
    cmp a:$2140
    bne @echo
    inx
    cpx #APU_IMAGE_BYTES
    bne @send
    stz a:$2142
    lda #2
    sta a:$2143
    stz a:$2141
    txa
    inc a
    sta a:$2140
    ldy #0
@driver:
    dey
    beq @failed
    lda a:$2143
    cmp #$a5
    bne @driver

    txa
    inc a
    rts
@failed:
    lda #0
    rts
.endproc
.byte "TOKENS4SNES-AUDIO",0
apu_image: .res APU_IMAGE_BYTES
