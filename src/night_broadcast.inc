; Eight 32-byte side records for a journal retaining four consecutive nights.
; Stage generation N+1 outside the visible history, then publish its filing.
AIR_BASE = LOG_BASE+$20
AIR_MAGIC = $5242
AIR_FORMAT = 1              ; stories260K, tok512, greedy relay, seed field zero
AIR_PULSE_FORMAT = 2        ; same tokenizer, top two, nonzero initial seed
AIR_BUF = $1570             ; 32-byte scene scratch, also used for bounded reads
AIR_INDEX = $1590
AIR_BYTE = $1592
AIR_DEST = $1594
AIR_COUNT = $7e33c8
AIR_IDS = $7e33d0           ; eight 16-bit token IDs

.ifdef CUT_AIR
.byte "MIDNIGHT-CUT-AIR",0
cut_air_tokens: .res 18
.endif

.proc air_slot
    .a16
    and #7
    .repeat 5
        asl a
    .endrepeat
    tax
    rts
.endproc

; Even an authored filing retires any old line at its destination. Fresh
; batteries and old-format saves require no writes outside the original log.
.proc prepare_broadcast
    .a16
    .i16
    lda a:LOG_SEQ
    inc a
    jsr air_slot
    lda f:AIR_BASE,x
    cmp #AIR_MAGIC
    bne :+
    lda #0
    store_battery_word AIR_BASE
:
.if .defined(LIVE_NIGHT) .or .defined(CUT_AIR)
    lda f:VOICE
    cmp #2
    bne @empty
    lda f:VISIBLE_PIECE
    beq @empty
    lda f:AIR_COUNT
    beq @empty
    cmp #9
    bcc @capture
@empty:
    rts
@capture:
    sta a:AIR_BUF+10
    stx a:AIR_INDEX
.ifdef LIVE_NIGHT
    lda f:PULSE_SEED
    beq @greedy_record
    lda #AIR_PULSE_FORMAT
    bra @format
@greedy_record:
.endif
    lda #AIR_FORMAT
@format:
    sta a:AIR_BUF+2
    lda a:LOG_SEQ
    inc a
    sta a:AIR_BUF+4
    lda a:PICK
    asl a
    ora a:CLUE
    sta a:AIR_BUF+6
.ifdef LIVE_NIGHT
    lda f:PULSE_SEED
    sta a:AIR_BUF+8
.else
    stz a:AIR_BUF+8
.endif
    ldx #0
@ids:
    txa
    lsr a
    cmp a:AIR_BUF+10
    lda #0
    bcs :+
    lda f:AIR_IDS,x
:
    sta a:AIR_BUF+12,x
    inx
    inx
    cpx #16
    bne @ids
    jsr air_crc
    sta a:AIR_BUF+28
    ldx a:AIR_INDEX
    ldy #2
@publish:
    lda a:AIR_BUF,y
    store_battery_word AIR_BASE+2
    inx
    inx
    iny
    iny
    cpy #30
    bne @publish
    ldx a:AIR_INDEX
    lda #AIR_MAGIC
    store_battery_word AIR_BASE
@done:
.endif
    rts
.endproc

.if .defined(LIVE_NIGHT) .or .defined(CUT_AIR)
; CRC-16/CCITT-FALSE over 26 payload bytes, including unused zero ID words.
.proc air_crc
    .a16
    .i16
    lda #$ffff
    ldx #2
@byte:
    sta a:AIR_BYTE
    lda a:AIR_BUF,x
    and #255
    xba
    eor a:AIR_BYTE
    ldy #8
@bit:
    asl a
    bcc :+
    eor #$1021
:
    dey
    bne @bit
    inx
    cpx #28
    bne @byte
    rts
.endproc

.endif

.ifdef LIVE_NIGHT
; Draw below this filing. Validate the complete record before using any ID
; as a display-table index. X on entry points just beyond the authored caption.
.proc draw_broadcast
    .a16
    .i16
    txa
    and #$ffc0
    clc
    adc #68
    sta a:AIR_DEST
    lda a:LOG_SEQ
    jsr air_slot
    lda f:AIR_BASE,x
    cmp #AIR_MAGIC
    bne @done
    ldy #2
@load:
    lda f:AIR_BASE+2,x
    sta a:AIR_BUF,y
    inx
    inx
    iny
    iny
    cpy #30
    bne @load
    lda a:AIR_BUF+2
    cmp #AIR_FORMAT
    beq @greedy
    cmp #AIR_PULSE_FORMAT
    bne @done
    lda a:AIR_BUF+8
    beq @done
    bra @identity
@greedy:
    lda a:AIR_BUF+8
    bne @done
@identity:
    lda a:AIR_BUF+4
    cmp a:LOG_SEQ
    bne @done
    lda a:LOG_ENTRIES
    and #3
    cmp a:AIR_BUF+6
    bne @done
    lda a:AIR_BUF+10
    beq @done
    cmp #9
    bcs @done
    asl a
    tax
@valid_id:
    lda a:AIR_BUF+10,x
    cmp #512
    bcs @done
    dex
    dex
    bne @valid_id
    jsr air_crc
    cmp a:AIR_BUF+28
    beq @render
@done:
    rts
@render:
    ldx a:AIR_DEST
    ldy #0
@label:
    lda live_tiles,y
    sta a:SHADOW,x
    inx
    inx
    iny
    iny
    cpy #8
    bne @label
    inx
    inx
    stz a:AIR_INDEX
    lda #23
    sta a:AIR_DEST
@piece:
    ldy a:AIR_INDEX
    lda a:AIR_BUF+12,y
    asl a
    tay
    lda display_offsets,y
    tay
    lda display_pieces,y
    and #255
    sta a:AIR_BYTE
    beq @next
@letter:
    iny
    lda display_pieces,y
    and #255
    ora #$2000
    sta a:SHADOW,x
    inx
    inx
    dec a:AIR_DEST
    beq @done
    dec a:AIR_BYTE
    bne @letter
@next:
    inc a:AIR_INDEX
    inc a:AIR_INDEX
    dec a:AIR_BUF+10
    bne @piece
    rts
.endproc
.endif
