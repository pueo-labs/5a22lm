; Subject placement, relations and detail scatter. Mirrors ground_place,
; apply_rel, place_dependents, place_all, apply_srel and scatter.
MT = $fc
MT2 = $fe
SMA = $0360
SMB = $0362
GP_I = $0364
GP_X = $0366
GP_O = $0368
GP_W = $036a
GP_H = $036c
GP_G = $036e
GP_T = $0370
GP_LO = $0372
GP_HI = $0374
GP_A = $0376
GP_B = $0378
GP_N = $037a
GP_TOT = $037c
GP_CX = $037e
GP_Y = $0380
AR_A = $0382
AR_R = $0384
AR_B = $0386
AR_OA = $0388
AR_OB = $038a
AR_N = $038c
AR_K = $038e
AR_CX = $0390
AR_X = $0392
NW_X = $0394
NW_Y = $0396
NW_END = $0398
NW_YEND = $039a
NW_F = $039c
SR_A = $039e
SR_X0 = $03a0
SR_DX = $03a2
PA_I = $03a4
PA_FIRST = $03a6
PA_DX = $03a8
PA_W = $03aa
PA_X = $03ac
PA_NPLACED = $03ae
PA_ORDER = $03b0              ; 8 bytes
PA_NORDER = $03b8
PA_PLACED = $0740             ; 8 bytes
PA_OBJ = $0748
PA_W3 = $074a
PA_C = $074c
PA_J = $074e
PA_JO = $0750
MG_ROOT = $03ba
MG_K = $03bc
RO_T = $03be

; Object A's record offset in X.
.macro OBJOFF
    asl a
    asl a
    asl a
    asl a
    tax
.endmacro

; Signed max and min of A and X.
.proc smax
    .a16
    .i16
    sta SMA
    stx SMB
    sec
    sbc SMB
    BGES @a
    lda SMB
    rts
@a:
    lda SMA
    rts
.endproc
.proc smin
    .a16
    .i16
    sta SMA
    stx SMB
    sec
    sbc SMB
    BLTS @a
    lda SMB
    rts
@a:
    lda SMA
    rts
.endproc

; Material at pixel (A, Y), signed. Empty outside the 256 by 160 field.
.proc mat_at
    .a16
    .i16
    cmp #256
    bcs @empty
    sta MT
    tya
    cmp #160
    bcs @empty
    and #$fffc
    asl a
    asl a
    asl a
    asl a
    sta MT2
    lda MT
    lsr a
    lsr a
    clc
    adc MT2
    tax
    lda a:MATS,x
    and #$00ff
    rts
@empty:
    lda #M_E
    rts
.endproc

; First row in pixels of ground X at column pixel A, $ff for none.
.proc surface_at
    .a16
    .i16
    cmp #256
    bcs @none
    lsr a
    lsr a
    sta MT
    txa
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc MT
    tax
    lda a:SURF,x
    and #$00ff
    rts
@none:
    lda #$ff
    rts
.endproc

; Carry clear when material A is the ground X.
.proc ground_ok
    .a16
    .i16
    sta MT
    lda f:ground_need,x
    and #$00ff
    cmp MT
    beq @yes
    sec
    rts
@yes:
    clc
    rts
.endproc
ground_need: .byte M_LAND, M_WATER, M_FLOOR, M_E, M_WALL

; Rest object A on its ground near x = X. Carry clear on success.
.proc ground_place
    .a16
    .i16
    jsr s_yield                ; the show gets its field
    sta GP_I
    stx GP_X
    OBJOFF
    stx GP_O
    lda a:OBJS+O_W,x
    and #$00ff
    sta GP_W
    lda a:OBJS+O_H,x
    and #$00ff
    sta GP_H
    lda a:OBJS+O_GROUND,x
    and #$00ff
    sta GP_G
    lda GP_W
    ldx #3
    jsr div16
    sta GP_T
    lda #0
    sec
    sbc GP_T
    sta GP_LO
    lda #256
    sec
    sbc GP_W
    clc
    adc GP_T
    sta GP_HI
    lda GP_X
    ldx GP_LO
    jsr smax
    ldx GP_HI
    jsr smin
    sta GP_X
    lda GP_G
    cmp #G_SKY
    bne @wall
    ldx GP_O
    lda GP_X
    sta a:OBJS+O_X,x
    lda a:OBJS+O_Y,x
    bne :+
    lda #12
    sta a:OBJS+O_Y,x
:   clc
    rts
@wall:
    cmp #G_WALL
    bne @ground
    ldx GP_O
    lda GP_X
    and #$fff8
    sta a:OBJS+O_X,x
    clc
    rts
@ground:
    lda GP_W
    lsr a
    lsr a
    clc
    adc GP_X
    sta GP_A
    lda GP_W
    asl a
    clc
    adc GP_W
    lsr a
    lsr a
    clc
    adc GP_X
    ldx GP_A
    jsr smax
    sta GP_B
    ldx #0
@clear:
    stz a:HIST,x
    inx
    inx
    cpx #40
    bne @clear
    stz GP_N
    stz GP_TOT
    lda GP_A
    sta GP_CX
@scan:
    lda GP_B
    sec
    sbc GP_CX
    BLTS @counted
    inc GP_TOT
    lda GP_CX
    ldx GP_G
    jsr surface_at
    cmp #$ff
    beq :+
    lsr a
    lsr a
    tax
    sep #$20
    .a8
    inc a:HIST,x
    rep #$20
    .a16
    inc GP_N
:   lda GP_CX
    clc
    adc #4
    sta GP_CX
    bra @scan
@counted:
    ; n * 10 < total * 6 fails.
    lda GP_N
    asl a
    sta GP_T
    asl a
    asl a
    clc
    adc GP_T
    sta GP_T
    lda GP_TOT
    asl a
    sta GP_Y
    asl a
    clc
    adc GP_Y
    sta GP_Y
    lda GP_T
    cmp GP_Y
    bcs :+
    sec
    rts
:   lda GP_N
    lsr a
    sta GP_T                   ; k
    stz GP_Y                   ; cumulative
    ldx #0
@median:
    cpx #40
    bcs @row
    lda a:HIST,x
    and #$00ff
    clc
    adc GP_Y
    sta GP_Y
    cmp GP_T
    beq :+
    bcs @row
:   inx
    bra @median
@row:
    txa
    asl a
    asl a
    sta GP_T                   ; surface row in pixels
    ldx GP_O
    lda GP_G
    bne @depth
    lda a:OBJS+O_EMBED,x
    bra @foot
@depth:
    lda a:OBJS+O_DEPTH,x
@foot:
    and #$00ff
    clc
    adc GP_T
    sta GP_T                   ; foot
    cmp #159
    bcc :+
    sec
    rts
:   lda GP_G
    cmp #G_WATER
    bne @stand
    lda GP_W
    lsr a
    clc
    adc GP_X
    ldy GP_T
    jsr mat_at
    cmp #M_WATER
    beq @stand
    sec
    rts
@stand:
    lda GP_T
    sec
    sbc GP_H
    inc a
    sta GP_Y
    ldx GP_O
    lda a:OBJS+O_FLAGS,x
    and #F_BG
    beq @store
    lda GP_X
    clc
    adc #4
    and #$fff8
    sta GP_X
    lda GP_Y
    clc
    adc #4
    and #$fff8
    sta GP_Y
@store:
    lda GP_X
    sta a:OBJS+O_X,x
    lda GP_Y
    sta a:OBJS+O_Y,x
    clc
    rts
.endproc

; Top row of the object at record X for column A.
.proc top_of
    .a16
    .i16
    sta MT
    lda a:OBJS+O_VOFF,x
    clc
    adc #6
    tay
    lda [P_SUBJ],y
    clc
    adc MT
    tay
    lda [P_SUBJ],y
    and #$00ff
    rts
.endproc

; Relation AR_R of object AR_A to object AR_B.
.proc apply_rel
    .a16
    .i16
    lda AR_A
    asl a
    asl a
    asl a
    asl a
    sta AR_OA
    lda AR_B
    asl a
    asl a
    asl a
    asl a
    sta AR_OB
    lda AR_R
    cmp #R_ON
    beq @on
    cmp #R_IN
    bne :+
    jmp @in
:   cmp #R_BY
    bne :+
    jmp @by
:   jmp @under
@on:
    stz AR_N
    stz AR_K
    ldx #0
@peers:
    lda NRELS
    asl a
    asl a
    sta MT
    cpx MT
    bcs @spread
    lda a:RELS+2,x
    and #$00ff
    cmp AR_B
    bne @np
    lda a:RELS+1,x
    and #$00ff
    cmp #R_ON
    bne @np
    lda a:RELS,x
    and #$00ff
    cmp AR_A
    bne :+
    lda AR_K
    bne :+
    lda AR_N
    ora #$8000                 ; remember the first position
    sta AR_K
:   inc AR_N
@np:
    inx
    inx
    inx
    inx
    bra @peers
@spread:
    lda AR_K
    and #$7fff
    inc a
    ldx AR_OB
    pha
    lda a:OBJS+O_W,x
    and #$00ff
    plx
    jsr mul16
    ldx AR_N
    inx
    jsr div16
    ldx AR_OB
    clc
    adc a:OBJS+O_X,x
    sta AR_CX
    sec
    sbc a:OBJS+O_X,x
    ldx #0
    jsr smax
    pha
    ldx AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    dec a
    tax
    pla
    jsr smin
    ldx AR_OB
    jsr top_of
    sta MT2
    ldx AR_OA
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    eor #$ffff
    sec
    adc AR_CX
    sta a:OBJS+O_X,x
    ldy AR_OB
    lda a:OBJS+O_Y,y
    clc
    adc MT2
    sta MT2
    lda a:OBJS+O_H,x
    and #$00ff
    eor #$ffff
    sec
    adc MT2
    inc a
    sta a:OBJS+O_Y,x
    jmp @deps
@in:
    ldx AR_OB
    lda a:OBJS+O_KEY,x
    and #$00ff
    cmp #K_CASE
    bne :+
    lda #59
    bra @shelf
:   lda a:OBJS+O_H,x
    and #$00ff
    asl a
    ldx #3
    jsr div16
@shelf:
    sta MT2
    ldx AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:OBJS+O_X,x
    sta MT
    lda a:OBJS+O_Y,x
    clc
    adc MT2
    sta MT2
    ldx AR_OA
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    eor #$ffff
    sec
    adc MT
    sta a:OBJS+O_X,x
    lda a:OBJS+O_H,x
    and #$00ff
    eor #$ffff
    sec
    adc MT2
    sta a:OBJS+O_Y,x
    jmp @deps
@by:
    ldx AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    adc #6
    sta AR_X                   ; right
    ldx AR_OA
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc AR_X
    sta MT
    lda #252
    sec
    sbc MT
    BGES @side
    ldy AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc #6
    eor #$ffff
    sec
    adc a:OBJS+O_X,y
    sta AR_X
@side:
    ldx AR_OA
    ldy AR_OB
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WATER
    bne @land
    lda a:OBJS+O_GROUND,y
    and #$00ff
    cmp #G_WATER
    bne @land
    lda AR_X
    sta a:OBJS+O_X,x
    lda a:OBJS+O_H,y
    and #$00ff
    clc
    adc a:OBJS+O_Y,y
    sec
    sbc #2
    sta MT
    lda a:OBJS+O_H,x
    and #$00ff
    eor #$ffff
    sec
    adc MT
    sta a:OBJS+O_Y,x
    bra @deps
@land:
    lda AR_A
    ldx AR_X
    jsr ground_place
    bcc @deps
    ldx AR_OA
    lda AR_X
    sta a:OBJS+O_X,x
    bra @deps
@under:
    ldx AR_OA
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    clc
    adc a:OBJS+O_X,x
    adc #24
    sta MT2
    ldx AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    eor #$ffff
    sec
    adc MT2
    ldx #4
    jsr smax
    pha
    ldx AR_OB
    lda a:OBJS+O_W,x
    and #$00ff
    eor #$ffff
    sec
    adc #252
    tax
    pla
    jsr smin
    ldx AR_OB
    sta a:OBJS+O_X,x
    lda #12
    sta a:OBJS+O_Y,x
    rts
@deps:
    lda AR_A
    jmp place_dependents
.endproc

; Re-place everything that hangs on object A.
.proc place_dependents
    .a16
    .i16
    pha                        ; root at 3,s
    pea 0                      ; relation offset at 1,s
@first:
    lda NRELS
    asl a
    asl a
    cmp 1,s
    beq @second
    bcc @second
    lda 1,s
    tax
    lda a:RELS+2,x
    and #$00ff
    cmp 3,s
    bne @n1
    lda a:RELS+1,x
    and #$00ff
    cmp #R_UNDER
    beq @n1
    sta AR_R
    lda a:RELS,x
    and #$00ff
    sta AR_A
    lda 3,s
    sta AR_B
    jsr apply_rel
@n1:
    lda 1,s
    clc
    adc #4
    sta 1,s
    bra @first
@second:
    lda #0
    sta 1,s
@loop2:
    lda NRELS
    asl a
    asl a
    cmp 1,s
    beq @done
    bcc @done
    lda 1,s
    tax
    lda a:RELS,x
    and #$00ff
    cmp 3,s
    bne @n2
    lda a:RELS+1,x
    and #$00ff
    cmp #R_UNDER
    bne @n2
    sta AR_R
    lda a:RELS+2,x
    and #$00ff
    sta AR_B
    lda 3,s
    sta AR_A
    jsr apply_rel
@n2:
    lda 1,s
    clc
    adc #4
    sta 1,s
    bra @loop2
@done:
    pla
    pla
    rts
.endproc

; Carry set when object A hangs on another object.
.proc is_dependent
    .a16
    .i16
    sta MT
    ldx #0
@loop:
    lda NRELS
    asl a
    asl a
    sta MT2
    cpx MT2
    bcs @no
    lda a:RELS+1,x
    and #$00ff
    cmp #R_UNDER
    beq @under
    lda a:RELS,x
    bra @test
@under:
    lda a:RELS+2,x
@test:
    and #$00ff
    cmp MT
    beq @yes
    inx
    inx
    inx
    inx
    bra @loop
@no:
    clc
    rts
@yes:
    sec
    rts
.endproc

; Root of object A: follow resting relations up to eight times.
.proc root_of
    .a16
    .i16
    sta RO_T
    ldy #8
@hop:
    ldx #0
@find:
    lda NRELS
    asl a
    asl a
    sta MT2
    cpx MT2
    bcs @done
    lda a:RELS,x
    and #$00ff
    cmp RO_T
    bne @next
    lda a:RELS+1,x
    and #$00ff
    cmp #R_UNDER
    beq @next
    lda a:RELS+2,x
    and #$00ff
    sta RO_T
    dey
    bne @hop
    bra @done
@next:
    inx
    inx
    inx
    inx
    bra @find
@done:
    lda RO_T
    rts
.endproc

; Carry set when objects A and X are related or share a root.
.proc related
    .a16
    .i16
    sta T6
    stx T7
    ldx #0
@loop:
    lda NRELS
    asl a
    asl a
    sta MT2
    cpx MT2
    bcs @roots
    lda a:RELS,x
    and #$00ff
    sta MT
    lda a:RELS+2,x
    and #$00ff
    cmp T7
    bne :+
    lda MT
    cmp T6
    beq @yes
    lda a:RELS+2,x
    and #$00ff
:   cmp T6
    bne @next
    lda MT
    cmp T7
    beq @yes
@next:
    inx
    inx
    inx
    inx
    bra @loop
@roots:
    lda T6
    jsr root_of
    pha
    lda T7
    jsr root_of
    cmp 1,s
    beq @same
    pla
    clc
    rts
@same:
    pla
@yes:
    sec
    rts
.endproc

; Box extents of the object at offset X: T0 left, T1 right, T2 top, T3 bottom.
.proc box
    .a16
    .i16
    lda a:OBJS+O_X,x
    sta T0
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc T0
    sta T1
    lda a:OBJS+O_Y,x
    sta T2
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc T2
    sta T3
    rts
.endproc

; Gap between objects A and X in A (signed).
.proc obj_gap
    .a16
    .i16
    phx
    OBJOFF
    jsr box
    lda T0
    sta T4
    lda T1
    sta T5
    lda T2
    sta T6
    lda T3
    sta T7
    pla
    OBJOFF
    jsr box
    ; gx = max(a.left - b.right, b.left - a.right)
    lda T4
    sec
    sbc T1
    pha
    lda T0
    sec
    sbc T5
    plx
    jsr smax
    pha
    lda T6
    sec
    sbc T3
    pha
    lda T2
    sec
    sbc T7
    plx
    jsr smax
    plx
    jmp smax
.endproc

; Overlap area of objects A and X, zero when apart.
.proc obj_overlap
    .a16
    .i16
    phx
    OBJOFF
    jsr box
    lda T0
    sta T4
    lda T1
    sta T5
    lda T2
    sta T6
    lda T3
    sta T7
    pla
    OBJOFF
    jsr box
    ; w = min(rights) - max(lefts)
    lda T1
    ldx T5
    jsr smin
    pha
    lda T0
    ldx T4
    jsr smax
    sta MT
    pla
    sec
    sbc MT
    sta MT2
    beq @zero
    bmi @zero
    lda T3
    ldx T7
    jsr smin
    pha
    lda T2
    ldx T6
    jsr smax
    sta MT
    pla
    sec
    sbc MT
    beq @zero
    bmi @zero
    ldx MT2
    jmp mul16
@zero:
    lda #0
    rts
.endproc

; Carry set when water lies near the foot of object A.
.proc near_water
    .a16
    .i16
    OBJOFF
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc a:OBJS+O_Y,x
    dec a
    sta NW_F
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    adc #12
    sta NW_END
    lda a:OBJS+O_X,x
    sec
    sbc #12
    sta NW_X
    lda NW_F
    clc
    adc #20
    sta NW_YEND
@col:
    lda NW_X
    sec
    sbc NW_END
    BGES @no
    lda NW_F
    sec
    sbc #4
    sta NW_Y
@row:
    lda NW_Y
    sec
    sbc NW_YEND
    BGES @nextcol
    lda NW_X
    ldy NW_Y
    jsr mat_at
    cmp #M_WATER
    beq @yes
    lda NW_Y
    clc
    adc #4
    sta NW_Y
    bra @row
@nextcol:
    lda NW_X
    clc
    adc #4
    sta NW_X
    bra @col
@no:
    clc
    rts
@yes:
    sec
    rts
.endproc

; Scene relation A (object) and X (kind).
.proc apply_srel
    .a16
    .i16
    sta SR_A
    cpx #R_NEARWATER
    bne @done
    jsr near_water
    bcs @done
    lda SR_A
    OBJOFF
    lda a:OBJS+O_X,x
    sta SR_X0
    stz SR_DX
@try:
    lda SR_DX
    cmp #200
    bcs @done
    lda SR_X0
    clc
    adc SR_DX
    jsr @one
    bcc @done
    lda SR_X0
    sec
    sbc SR_DX
    jsr @one
    bcc @done
    lda SR_DX
    clc
    adc #8
    sta SR_DX
    bra @try
@done:
    rts
@one:
    tax
    lda SR_A
    jsr ground_place
    bcs @fail
    lda SR_A
    jsr near_water
    bcc @fail
    clc
    rts
@fail:
    sec
    rts
.endproc

; Move the group rooted at A to x = X. Carry clear on success.
.proc move_group
    .a16
    .i16
    sta MG_ROOT
    jsr ground_place
    bcc :+
    rts
:   lda MG_ROOT
    jsr place_dependents
    stz MG_K
@srel:
    lda MG_K
    cmp NSRELS
    bcs @done
    asl a
    tax
    lda a:SRELS,x
    and #$00ff
    pha
    jsr root_of
    cmp MG_ROOT
    bne @skip
    lda MG_K
    asl a
    tax
    lda a:SRELS+1,x
    and #$00ff
    tax
    pla
    pha
    jsr apply_srel
@skip:
    pla
    inc MG_K
    bra @srel
@done:
    clc
    rts
.endproc

.proc place_all
    .a16
    .i16
    stz PA_NPLACED
    stz PA_NORDER
    stz PA_I
@props:
    lda NOBJ
    and #$00ff
    cmp PA_I
    bne :+
    jmp @order
:   beq :+
    bcs :++
:   jmp @order
:   lda PA_I
    jsr is_dependent
    bcc :+
    jmp @nextprop
:   lda PA_I
    OBJOFF
    lda a:OBJS+O_FLAGS,x
    and #F_PROP
    bne @prop
    ; A free root: queue it, the first root of the primary goes first.
    ldx PA_NORDER
    lda PA_I
    sep #$20
    .a8
    sta a:PA_ORDER,x
    rep #$20
    .a16
    inc PA_NORDER
    jmp @nextprop
@prop:
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WALL
    bne :+
    jsr push_placed
    jmp @nextprop
:   lda a:OBJS+O_FLAGS,x
    and #F_TC
    beq @own
    lda a:OBJS+O_W,x
    and #$00ff
    lsr a
    eor #$ffff
    sec
    adc #128
    bra @put
@own:
    lda a:OBJS+O_X,x
@put:
    tax
    lda PA_I
    jsr ground_place
    lda PA_I
    jsr place_dependents
@nextprop:
    inc PA_I
    jmp @props
@order:
    lda PRIMARY
    jsr root_of
    sta PA_FIRST
    ; Move the primary root to the front, keeping the others in order.
    ldx #0
@find:
    cpx PA_NORDER
    bcs @place
    lda a:PA_ORDER,x
    and #$00ff
    cmp PA_FIRST
    beq @shift
    inx
    bra @find
@shift:
    cpx #0
    beq @front
    sep #$20
    .a8
    lda a:PA_ORDER-1,x
    sta a:PA_ORDER,x
    rep #$20
    .a16
    dex
    bra @shift
@front:
    sep #$20
    .a8
    lda PA_FIRST
    sta a:PA_ORDER
    rep #$20
    .a16
@place:
    stz PA_I                   ; order index
@each:
    lda PA_I
    cmp PA_NORDER
    bcc :+
    jmp @srels
:   jsr place_one
    inc PA_I
    bra @each
@srels:
    stz PA_I
@sr:
    lda PA_I
    cmp NSRELS
    bcs @done
    asl a
    tax
    lda a:SRELS+1,x
    and #$00ff
    pha
    lda a:SRELS,x
    and #$00ff
    plx
    pha
    jsr apply_srel
    pla
    jsr place_dependents
    inc PA_I
    bra @sr
@done:
    rts
.endproc

; Remember object PA_I as placed.
.proc push_placed
    .a16
    .i16
    ldx PA_NPLACED
    lda PA_I
    sep #$20
    .a8
    sta a:PA_PLACED,x
    rep #$20
    .a16
    inc PA_NPLACED
    rts
.endproc

; Place ordered root PA_ORDER[PA_I] from the centre outward.
.proc place_one
    .a16
    .i16
    ldx PA_I
    lda a:PA_ORDER,x
    and #$00ff
    sta PA_OBJ
    OBJOFF
    lda a:OBJS+O_W,x
    and #$00ff
    sta PA_W
    ldx #3
    jsr div16
    sta PA_W3
    lda PA_W
    lsr a
    eor #$ffff
    sec
    adc #128
    sta PA_C                   ; 128 - w / 2
    stz PA_DX
@scan:
    lda PA_DX
    cmp #256
    bcs @fallback
    lda PA_C
    clc
    adc PA_DX
    jsr try_x
    bcc @placed
    lda PA_C
    sec
    sbc PA_DX
    jsr try_x
    bcc @placed
    lda PA_DX
    clc
    adc #8
    sta PA_DX
    bra @scan
@fallback:
    lda PA_OBJ
    OBJOFF
    lda PA_C
    sta a:OBJS+O_X,x
    lda #60
    sta a:OBJS+O_Y,x
@placed:
    ldx PA_NPLACED
    lda PA_OBJ
    sep #$20
    .a8
    sta a:PA_PLACED,x
    rep #$20
    .a16
    inc PA_NPLACED
    rts
.endproc

; Carry clear when PA_OBJ rests at x = A clear of every placed free root.
.proc try_x
    .a16
    .i16
    jsr s_yield                ; the show gets its field
    sta PA_X
    lda #0
    sec
    sbc PA_W3
    sta MT
    lda PA_X
    sec
    sbc MT
    BLTS @no
    lda #256
    sec
    sbc PA_W
    clc
    adc PA_W3
    sec
    sbc PA_X
    BLTS @no
    lda PA_OBJ
    ldx PA_X
    jsr ground_place
    bcs @no
    lda PA_OBJ
    jsr place_dependents
    ldx #0
@clash:
    cpx PA_NPLACED
    bcs @yes
    stx PA_J
    lda a:PA_PLACED,x
    and #$00ff
    sta PA_JO
    OBJOFF
    lda a:OBJS+O_FLAGS,x
    and #F_PROP
    bne @next
    lda PA_OBJ
    ldx PA_JO
    jsr obj_gap
    sec
    sbc #6
    BLTS @no
@next:
    ldx PA_J
    inx
    bra @clash
@no:
    sec
    rts
@yes:
    clc
    rts
.endproc

; Scatter details. A = side (0 all, 1 left, 2 right), X = extra count.
; Returns the number added in A.
SC_SIDE = $0400+$300
SC_EXTRA = SC_SIDE+2
SC_N = SC_SIDE+4
SC_DI = SC_SIDE+6
SC_NEED = SC_SIDE+8
SC_YMIN = SC_SIDE+10
SC_YMAX = SC_SIDE+12
SC_PAL = SC_SIDE+14
SC_VOFF = SC_SIDE+16
SC_W = SC_SIDE+18
SC_H = SC_SIDE+20
SC_FY = SC_SIDE+22
SC_X = SC_SIDE+24
SC_Y = SC_SIDE+26
SC_NC = SC_SIDE+28
SC_GOAL = SC_SIDE+30
SC_K = SC_SIDE+32
SC_WANT = SC_SIDE+34
SC_YY = SC_SIDE+36
SC_XX = SC_SIDE+38
SC_PX = SC_SIDE+40
SC_PY = SC_SIDE+42
SC_LIM = SC_SIDE+44
.proc scatter
    .a16
    .i16
    sta SC_SIDE
    stx SC_EXTRA
    stz SC_N
    stz SC_DI
@detail:
    lda [P_SUBJ]
    xba
    and #$00ff
    cmp SC_DI
    bne :+
    jmp @done
:   lda SC_DI
    jsr detail_off
    tay
    lda [P_SUBJ],y
    and #$00ff
    sta SC_NEED
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta SC_WANT
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta SC_YMIN
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta SC_YMAX
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta MT                     ; times
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta SC_PAL
    iny
    lda [P_SUBJ],y
    sta SC_VOFF
    ldx TIME
    lda MT
@shift:
    cpx #0
    beq :+
    lsr a
    dex
    bra @shift
:   and #1
    bne :+
    jmp @nextdet
:   lda SC_SIDE
    beq :+
    lda SC_EXTRA
    sta SC_WANT
:   ldy SC_VOFF
    lda [P_SUBJ],y
    and #$00ff
    sta SC_W
    iny
    lda [P_SUBJ],y
    and #$00ff
    sta SC_H
    stz SC_NC
    lda SC_YMAX
    cmp #160
    bcc :+
    lda #160
:   sta SC_LIM
    lda SC_YMIN
    sta SC_FY
@row:
    lda SC_FY
    cmp SC_LIM
    bcc :+
    jmp @pickall
:   stz SC_X
@col:
    lda #256
    sec
    sbc SC_W
    cmp SC_X
    beq @nextrow
    bcc @nextrow
    lda SC_SIDE
    beq @test
    lda SC_X
    cmp #128
    lda #0
    rol a                      ; 1 when x >= 128
    eor #1                     ; 1 when x < 128
    sta MT
    lda SC_SIDE
    cmp #1
    beq :+
    lda #0
    bra :++
:   lda #1
:   cmp MT
    bne @nextx
@test:
    jsr scatter_ok
    bcs @nextx
    lda SC_NC
    cmp #255
    bcs @nextx
    asl a
    asl a
    tax
    lda SC_X
    sta a:SCAT,x
    lda SC_Y
    sta a:SCAT+2,x
    inc SC_NC
@nextx:
    lda SC_X
    clc
    adc #16
    sta SC_X
    bra @col
@nextrow:
    lda SC_FY
    clc
    adc #8
    sta SC_FY
    jmp @row
@pickall:
    lda NDET
    and #$00ff
    clc
    adc SC_WANT
    sta SC_GOAL
    stz SC_K
@pick:
    lda NDET
    and #$00ff
    cmp SC_GOAL
    bcc :+
    jmp @nextdet
:   cmp #8
    bcc :+
    jmp @nextdet
:   lda SC_NC
    bne :+
    jmp @nextdet
:   lda SC_K
    cmp #64
    bcc :+
    jmp @nextdet
:   inc SC_K
    lda NDET
    and #$00ff
    ldx #31
    jsr mul16
    clc
    adc SC_K
    tax
    phx
    lda SC_DI
    ldx #977
    jsr mul16
    eor SEED
    plx
    jsr rnd
    and #$00ff
    ldx SC_NC
    jsr mul16
    xba
    and #$00ff
    asl a
    asl a
    tax
    lda a:SCAT,x
    sta SC_PX
    lda a:SCAT+2,x
    sta SC_PY
    ; Keep details apart: |dx| + |dy| > 40 for every detail so far.
    ldx #0
@apart:
    lda NDET
    and #$00ff
    asl a
    asl a
    asl a
    sta MT
    cpx MT
    bcs @add
    lda a:DETS+D_X,x
    sec
    sbc SC_PX
    jsr abs16
    sta MT2
    lda a:DETS+D_Y,x
    sec
    sbc SC_PY
    jsr abs16
    clc
    adc MT2
    cmp #41
    bcs :+
    jmp @pick
:   txa
    clc
    adc #8
    tax
    bra @apart
@add:
    lda NDET
    and #$00ff
    asl a
    asl a
    asl a
    tax
    sep #$20
    .a8
    lda SC_DI
    sta a:DETS+D_DET,x
    lda SC_PAL
    sta a:DETS+D_PAL,x
    rep #$20
    .a16
    lda SC_PX
    sta a:DETS+D_X,x
    lda SC_PY
    sta a:DETS+D_Y,x
    lda SC_VOFF
    sta a:DETS+D_VOFF,x
    sep #$20
    .a8
    inc NDET
    rep #$20
    .a16
    inc SC_N
    jmp @pick
@nextdet:
    inc SC_DI
    jmp @detail
@done:
    lda SC_N
    rts
.endproc

; Carry clear when a detail fits at (SC_X, SC_FY): its ground test and a
; clear margin from every object. Sets SC_Y.
.proc scatter_ok
    .a16
    .i16
    jsr s_yield                ; the show gets its field
    lda SC_FY
    sec
    sbc SC_H
    inc a
    sta SC_Y
    lda SC_NEED
    cmp #M_E
    bne @water
    lda SC_Y
    sta SC_YY
@ey:
    lda SC_H
    clc
    adc SC_Y
    sec
    sbc SC_YY
    bne *+5
    jmp @clear
    JLTS @clear
    lda SC_X
    sta SC_XX
@ex:
    lda SC_W
    clc
    adc SC_X
    sec
    sbc SC_XX
    beq @enext
    BLTS @enext
    lda SC_XX
    ldy SC_YY
    jsr mat_at
    cmp #M_E
    beq :+
    jmp @no
:   lda SC_XX
    clc
    adc #4
    sta SC_XX
    bra @ex
@enext:
    lda SC_YY
    clc
    adc #4
    sta SC_YY
    bra @ey
@water:
    cmp #M_WATER
    bne @land
    lda SC_X
    ldy SC_Y
    jsr water_at
    bcc *+5
    jmp @no
    lda SC_X
    clc
    adc SC_W
    dec a
    pha
    ldy SC_Y
    jsr water_at
    pla
    bcc *+5
    jmp @no
    ldy SC_FY
    jsr water_at
    bcc *+5
    jmp @no
    lda SC_X
    ldy SC_FY
    jsr water_at
    bcc *+5
    jmp @no
    bra @clear
@land:
    lda SC_W
    lsr a
    clc
    adc SC_X
    pha
    lda SC_FY
    inc a
    tay
    pla
    pha
    jsr mat_at
    cmp #M_LAND
    beq :+
    pla
    jmp @no
:   pla
    ldy SC_Y
    jsr mat_at
    cmp #M_WATER
    bne *+5
    jmp @no
@clear:
    ldx #0
@objs:
    lda NOBJ
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta MT
    cpx MT
    bcs @yes
    lda a:OBJS+O_GROUND,x
    and #$00ff
    cmp #G_WALL
    beq @nexto
    ; x + w + 4 <= o.x
    lda SC_X
    clc
    adc SC_W
    adc #4
    sec
    sbc a:OBJS+O_X,x
    beq @nexto
    BLTS @nexto
    ; x >= o.x + o.w + 4
    lda a:OBJS+O_W,x
    and #$00ff
    clc
    adc a:OBJS+O_X,x
    adc #4
    sta MT2
    lda SC_X
    sec
    sbc MT2
    BGES @nexto
    ; y + h + 2 <= o.y
    lda SC_Y
    clc
    adc SC_H
    adc #2
    sec
    sbc a:OBJS+O_Y,x
    beq @nexto
    BLTS @nexto
    ; y >= o.y + o.h + 2
    lda a:OBJS+O_H,x
    and #$00ff
    clc
    adc a:OBJS+O_Y,x
    adc #2
    sta MT2
    lda SC_Y
    sec
    sbc MT2
    BGES @nexto
    bra @no
@nexto:
    txa
    clc
    adc #16
    tax
    jmp @objs
@yes:
    clc
    rts
@no:
    sec
    rts
.endproc

; Carry clear when pixel (A, Y) is water. A survives.
.proc water_at
    .a16
    .i16
    pha
    jsr mat_at
    cmp #M_WATER
    beq @yes
    pla
    sec
    rts
@yes:
    pla
    clc
    rts
.endproc
