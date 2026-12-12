; Sound CPU transport for A Good Measure. Original 65816 code.
; The resident IPL takes the band image in two blocks, one per ROM bank,
; then jumps to the driver at $0200. Later commands use an acknowledged
; epoch on port 0.

; In: A8, XY16, D = 0. Out: A = first epoch, or zero if the IPL or the
; driver never answered.
.proc apu_boot
    .a8
    .i16
    ldy #0
@ready:
    dey
    beq @fail
    lda a:$2140
    cmp #$aa
    bne @ready
    lda a:$2141
    cmp #$bb
    bne @ready
    ldx #$0200
    stx a:$2142
    lda #1
    sta a:$2141
    lda #$cc
    sta a:$2140
@first:
    cmp a:$2140
    bne @first
    lda #^sound_one
    sta z:SRC+2
    ldx #.loword(sound_one)
    stx z:SRC
    ldx #SOUND_ONE_BYTES
    jsr send_block
    ldx #$0200+SOUND_ONE_BYTES
    stx a:$2142
    xba
    lda #1
    sta a:$2141
    xba
    sta a:$2140
@second:
    cmp a:$2140
    bne @second
    lda #^sound_two
    sta z:SRC+2
    ldx #.loword(sound_two)
    stx z:SRC
    ldx #SOUND_TWO_BYTES
    jsr send_block
    ldx #$0200
    stx a:$2142
    stz a:$2141
    sta a:$2140
    sta z:EPOCH
    lda #8
    sta z:T0
@outer:
    ldy #0
@driver:
    lda a:$2143
    cmp #$a5
    beq @ready_driver
    dey
    bne @driver
    dec z:T0
    bne @outer
    bra @fail
@ready_driver:
    lda z:EPOCH
    rts
@fail:
    lda #0
    rts
.endproc

; Send X bytes from [SRC]. Returns the next kick value in A (never zero).
.proc send_block
    .a8
    .i16
    stx z:COUNT
    ldy #0
@byte:
    lda [SRC],y
    sta a:$2141
    tya
    sta a:$2140
@wait:
    cmp a:$2140
    bne @wait
    iny
    cpy z:COUNT
    bne @byte
    tya
    inc a
    bne :+
    inc a
:
    rts
.endproc

; A8: A = command, X = the two argument bytes for ports 2 and 3.
.proc band_command
    .a8
    .i16
    sta a:$2141
    stx a:$2142
    jsr next_epoch
    sta a:$2140
    ldy #0
@ack:
    cmp a:$2140
    beq @done
    dey
    bne @ack
@done:
    rts
.endproc

.proc next_epoch
    .a8
    lda z:EPOCH
    inc a
    bne :+
    inc a
:
    sta z:EPOCH
    rts
.endproc

; Copy the song image in WRAM to the sound CPU, two bytes per handshake.
.proc band_load
    .a8
    .i16
    lda z:EPOCH
    beq @done
    ldx #SONG_BYTES/2
    lda #3
    jsr band_command
    ldy #0
@pair:
    ldx a:SONG,y
    stx a:$2142
    jsr next_epoch
    sta a:$2140
@wait:
    cmp a:$2140
    bne @wait
    iny
    iny
    cpy #SONG_BYTES
    bne @pair
@done:
    rts
.endproc

; Start the loaded song. A8: VENUE selects the mix.
.proc band_play
    .a8
    .i16
    lda z:EPOCH
    beq @done
    ldx z:VENUE
    lda #1
    jsr band_command
    lda #$ff
    sta z:BAND_BAR
    stz z:STARTED
    stz z:ENDED
@done:
    rts
.endproc

.proc band_stop
    .a8
    .i16
    lda z:EPOCH
    beq @done
    ldx #0
    lda #2
    jsr band_command
@done:
    stz z:STARTED
    lda #$ff
    sta z:BAND_BAR
    rts
.endproc

; Read the band's bar, step and onset count. A step read that changes
; while the bar is read is discarded until the next frame.
.proc band_poll
    .a8
    .i16
    lda z:EPOCH
    beq @done
    lda a:$2142
    sta z:T0
    lda a:$2141
    sta z:T1
    lda a:$2143
    sta z:T2
    lda a:$2142
    cmp z:T0
    bne @done
    lda z:T1
    cmp #$ff
    bne @playing
    lda z:STARTED
    beq @done
    lda #1
    sta z:ENDED
    stz z:STARTED
    lda #$ff
    sta z:BAND_BAR
    rts
@playing:
    lda #1
    sta z:STARTED
    lda z:T1
    sta z:BAND_BAR
    lda z:T0
    sta z:BAND_STEP
    lda z:T2
    sta z:BAND_ONSETS
@done:
    rts
.endproc
