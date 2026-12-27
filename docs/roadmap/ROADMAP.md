<!-- Derived from docs/roadmap/roadmap.toml. Edit the TOML first. -->

# CamCraft roadmap

Work is planned by cut since 2026-12-27. Each area is one cut, and the last area holds what is in no cut yet. The version labels (`v0.35.0` and so on) decide what is in a cut. The subject areas of before, with their exit criteria, are in [SUBJECTS.md](SUBJECTS.md).

> Each area is one cut. The label vX.Y.0 decides which issues are in it, and its groups give the order. An issue counts as done when it is closed on GitHub. Core issues are the issues of the area with label P1, P2, P3 or P4; with fewer than 10 of them, every issue is a core issue. Percent = done core issues / all core issues x 100, rounded down. Any open P1 or P2 is picked first, of any area. After that the active cut is worked in group order, oldest first. A cut closes when its tag is made: what is not finished moves to the next cut, with its label. The label is a plan and not an approval to merge; the maintainer names the final list (label cut-list).

## Cuts at a glance

| Order | Cut | Status | Issues | Parked |
|---|---|---|---|---|
| 1 | Cut 0.34.0 | active | 22 | 0 |
| 2 | Cut 0.35.0 | active | 194 | 0 |
| 3 | Cut 0.36.0 | next | 168 | 0 |
| 4 | Cut 0.37.0 | later | 160 | 0 |
| 5 | Cut 0.38.0 | later | 169 | 0 |
| 6 | Later: in no cut yet | later | 294 | 152 |

## 1. Cut 0.34.0

Status: **active**.

The cut that is made now. The split point is bbf57640d2. New work does not go into this cut, only cut fixes.

**Why here.** It is in its release tests.

**Exit criteria**

- [ ] Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- [ ] No open P1 is in the cut without a line under Known issues.
- [ ] The release gate is green on the head of the release branch.
- [ ] The release pull request has a clean counted review.
- [ ] A person or the maintainer session opened the built web app in a real browser.

### In this cut

Issues: #8281, #8351, #8378, #8386, #8469, #8596, #8648, #8796, #8811, #9237, #9269, #9270, #9272, #9280, #9281, #9289, #9290, #9293, #9299, #9318, #9319, #9328

## 2. Cut 0.35.0

Status: **active**.

The open P1 and P2 defects, the pull requests that are already written, the P3 defects of wrong paths and missed checks, and 2D Contour complete on Pathplanner V2.

**Why here.** Safety first, then the work that is already written, so that the number of open pull requests goes down.

**Exit criteria**

- [ ] Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- [ ] No open P1 is in the cut without a line under Known issues.
- [ ] The release gate is green on the head of the release branch.
- [ ] The release pull request has a clean counted review.
- [ ] A person or the maintainer session opened the built web app in a real browser.

### P1: unsafe or wrong output

Issues: #6696, #7377, #7469, #8395, #8587, #9056, #9059, #9116, #9259, #9266, #9310, #9331, #9342, #9351, #9360, #9365, #9377, #9392, #9395, #9400, #9402, #9404, #9406, #9407, #9412, #9415, #9432, #9433, #9434, #9441, #9445, #9447, #9460, #9470, #9477

### P2: main broken, or a regression with no workaround

Issues: #3325, #3753, #4819, #6112, #6545, #7372, #7613, #8844, #8967, #9123, #9418, #9421, #9426

### Open pull requests

Issues: #4725, #5013, #6486, #6481, #6684, #7575, #7907, #7782, #7780, #7778, #8117, #7216, #8246, #7712, #8355, #8172, #8510, #8418, #8584, #8079, #8595, #8664, #8650, #8759, #8786, #8737, #8658, #8782, #8862, #8886, #8812, #8800, #8891, #4890, #8894, #8881, #8926, #8987, #8994, #8609, #9040, #9020, #9051, #9055, #9061, #8745, #9095, #8814, #9022, #8750, #9124, #8932, #8908, #8124, #9069, #9150, #9148, #9149, #9134, #9144, #9184, #4889, #8986, #8946, #9179, #9219, #9255, #8691, #9241, #9161, #9118, #9253, #9137, #9325, #9230, #9288, #9345, #9307, #9261, #9238, #9287, #9224, #9476, #9180, #9462

### Bugs without a pull request: wrong path, missed check, stale result

Issues: #8387, #8681, #8692, #8729, #8777, #8831, #8896, #8924, #8945, #8954, #8978, #9021, #9035, #9075, #9080, #9085, #9091, #9102, #9103, #9114, #9146, #9147, #9257, #9337, #9352, #9437, #9439, #9459

### Bugs without a pull request: a correct job is refused, does not end, or cannot be set up

Issues: #7121, #7370, #8165, #8208, #8210, #8273, #8396, #8410, #8430, #8773, #8921, #8922, #9098, #9181, #9308, #9327, #9355, #9427, #9435, #9436, #9463, #9464, #9465, #9466, #9467, #9469

### V2 path planner: complete 2D Contour

Issues: #7928, #8185, #8310, #8324

### Added after the plan

Issues: #9067, #9077, #9092

## 3. Cut 0.36.0

Status: **next**.

Pathplanner V2 for all 2D operations (2D Pocket, 2D Adaptive, 2D Offset and the other kinds), the P2 and P3 defects that are left, and safe G-code for the common controls. The defects of the old path planner are one group: what V2 replaces can be closed.

**Why here.** The 2D operations are the most used ones, and V2 (#4023) blocks the 3D, turning and multi-axis work.

**Exit criteria**

- [ ] Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- [ ] No open P1 is in the cut without a line under Known issues.
- [ ] The release gate is green on the head of the release branch.
- [ ] The release pull request has a clean counted review.
- [ ] A person or the maintainer session opened the built web app in a real browser.

### V2 path planner: 2D Pocket, 2D Adaptive, 2D Offset and the other 2D kinds (steps 1 to 5)

Issues: #1449, #4236, #4241, #4308, #4444, #4619, #4648, #4652, #4679, #4714, #4715, #4743, #4745, #4760, #4801, #4852, #4878, #4879, #4880, #4883, #4884, #4885, #4886, #4887, #4888, #4891, #4892, #4893, #4894, #4895, #4896, #4897, #4898, #5003, #5356, #7378, #7438, #7494, #7537, #7646, #7656, #7783, #7790, #7792, #7794, #7795, #7799, #7800, #7801, #7802, #7945, #8195

### Safety gaps, other P2 and P3 work

Issues: #1448, #1565, #1842, #1950, #2472, #2849, #3035, #3327, #3408, #5153, #5312, #5440, #5449, #5637, #5645, #5690, #5792, #5794, #6367, #6555, #6594, #6622, #6919, #7030, #7072, #7089, #7175, #7280, #7344, #7444, #7528, #7584, #7629, #7666, #7688, #7767, #7811, #8061, #8536, #8546, #8575, #8579, #8687, #8887, #8930, #9024, #9044, #9071, #9082, #9090, #9093, #9094, #9117, #9141, #9203, #9204, #9263, #9278, #9313, #9314, #9339, #9348, #9366, #9386, #9388, #9393, #9394, #9398, #9401, #9438, #9442

### Safe G-code for the common controls

Issues: #1978, #1979, #2322, #2725, #2886, #2949, #3063, #3291, #3565, #4095, #4130, #4313, #4345, #4519, #5215, #8443

### 2D quality

Issues: #1570, #2645, #3237, #3238, #3282, #4300, #4309, #4570, #4669, #6386, #7882

### Old path planner: drop what V2 replaces

Issues: #1010, #1587, #2753, #2759, #3734, #3754, #3932, #3933, #3934, #4610, #5568, #6102, #6103, #6104, #7374, #7375, #7376, #8298

## 4. Cut 0.37.0

Status: **later**.

Simulation and verify, import, setup and workspace, 3D quality, one command path for the app (Session API), and Pathplanner V2 for drilling, probing and sheet profiles.

**Why here.** With correct 2D paths and safe G-code, a user must next be able to trust the simulation and finish a job in the app.

**Exit criteria**

- [ ] Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- [ ] No open P1 is in the cut without a line under Known issues.
- [ ] The release gate is green on the head of the release branch.
- [ ] The release pull request has a clean counted review.
- [ ] A person or the maintainer session opened the built web app in a real browser.

### V2 path planner: drilling, probing and sheet profiles (step 6)

Issues: #4907, #4908, #4909, #4910, #4911, #4912, #4913, #4914, #4946, #4947, #4948, #4949, #4950, #8187

### Simulation and verify

Issues: #2193, #2219, #2220, #2221, #2222, #2587, #2588, #2589, #2591, #3600, #3919, #4124, #4126, #4465, #4812, #5082, #5760, #5859, #8511, #8558, #8618, #9009

### Import, setup and workspace

Issues: #1122, #1323, #1437, #1511, #1592, #1875, #1876, #2039, #2500, #2507, #2721, #2722, #2723, #2733, #3076, #4274, #4577, #4861, #5144, #5145, #5147, #5176, #5501, #5507, #5508, #5525, #5548, #5656, #5667, #5707, #5856, #5861, #5862, #5863, #5889, #6365, #6374, #6387, #7814, #7815, #8362, #8719

### 3D quality

Issues: #1850, #1851, #1892, #2371, #2467, #2743, #3621, #3624, #3760, #5442, #5591, #5864, #5865, #5875

### One command path for the app (Session API)

Issues: #6875, #6892, #6897, #6898, #7219

### Asked for by the maintainer, not on the roadmap yet

Issues: #6038, #6126, #6442, #6567, #6595, #7285, #7523, #7563, #7692, #7959, #7969, #8003, #8043, #8175, #8309, #8700, #8985, #9004, #9344

### Surface and tooling, not on the roadmap yet

Issues: #31, #2251, #3269, #5954, #5957, #5958, #5959, #5960, #5962, #5964, #5980, #5984, #6063, #6129, #6136, #6137, #6251, #6256, #6300, #6301, #6359, #6570, #6571, #7224, #7320, #7406, #7516, #7535, #7555, #7556, #7560, #7711, #7713, #7714, #7715, #7736, #7905, #8717, #8721, #8722, #8757, #9083, #9326, #9450

## 5. Cut 0.38.0

Status: **later**.

Pathplanner V2 for turning, 3D Finish, EDM and multi-axis, then turning and mill-turn, sheet cutting and nesting, multi-axis, MCP, build and process.

**Why here.** These need the kernel stages of the cuts before.

**Exit criteria**

- [ ] Each issue with the label of the cut is closed, moved to a later cut, or stands under Known issues.
- [ ] No open P1 is in the cut without a line under Known issues.
- [ ] The release gate is green on the head of the release branch.
- [ ] The release pull request has a clean counted review.
- [ ] A person or the maintainer session opened the built web app in a real browser.

### V2 path planner: steps 7 to 10

Issues: #4023, #4915, #4916, #4917, #4918, #4919, #4920, #4921, #4922, #4923, #4924, #4925, #4926, #4927, #4928, #4929, #4930, #4931, #4932, #4934, #4935, #4936, #4937, #4938, #4939, #4940, #4941, #4942, #4943, #4944, #4945, #4951, #4953, #4954, #4955, #4956, #4957, #4958, #4959, #4960, #4961, #4962, #4963, #4964, #4965, #4966, #4968, #4969, #4970, #4971, #4972, #8188

### Turning and mill-turn

Issues: #1468, #1906, #2226, #3407, #3409, #3410, #3434, #3481, #3643, #4229, #4599, #5565

### Sheet cutting, nesting and EDM

Issues: #1447, #1521, #1809, #1872, #1884, #1885, #1905, #2130, #2160, #2161, #2163, #2166, #2398, #2692, #2695, #2696, #2703, #2871, #2873, #3179, #3183, #3218, #3842, #4081, #4354, #4355, #4356, #4578, #4579, #4589, #4672, #5052, #5054

### Multi-axis

Issues: #763, #904, #1969, #2224, #2495, #2772, #2851, #2852, #3330, #3568, #3591, #3649, #4618, #4653, #5009, #5313, #5325, #5435, #5436, #5437, #5585, #5666, #7839

### MCP, build and process

Issues: #900, #1877, #1887, #2908, #3163, #3190, #3191, #3199, #3320, #3400, #3427, #3429, #3432, #3436, #3461, #3484, #3493, #3557, #3601, #3764, #3783, #3784, #3785, #3789, #3803, #3812, #3813, #3816, #3817, #3835, #3836, #5133, #5207, #5224, #5249, #5276, #5277, #5278, #5282, #5303, #5345, #5416, #5420, #5835, #5839, #6084, #6638, #8594, #9228

## 6. Later: in no cut yet

Status: **later**.

Open issues that no cut has, by subject, then by priority, then the oldest first. Parked issues are not worked.

**Why here.** An issue gets a cut when the plan of the next cut is written.

### Path kernel and 2D milling

Issues: #3373, #3375, #6034, #9483, #3197, #3198, #4582, #6483, #6806, #6807, #7107, #7466, #7486, #8125, #8132, #8781, #8794, #8888, #9295, #9296, #9297, #9298, #47, #6689, #7020, #7553, #8689, #8690, #8791, #9160, #9191, #9197, #9201, #9468

### Safe G-code for the common controls

Issues: #2070, #2071, #2072, #2073, #2603, #3095, #5315, #6314, #6315, #6317, #6318, #6333, #6337, #6338, #6340, #6341, #6342, #6349, #6350, #6351, #6352, #6353, #6354, #6392, #6393, #6394, #6395, #6396, #6399, #6410, #6411, #6412, #6413, #6416, #6417, #6418, #6498, #6499, #6500, #6501, #6502, #6503, #6504, #6505, #6506, #6507, #6516, #6671, #6720, #6983, #6984, #6985, #7093, #7094, #7095, #7096, #7097, #7098, #7099, #7101, #7144, #7756, #8076, #9378, #3498, #5620, #6075, #7050, #7083, #7136, #7137, #7138, #7601, #7727, #7728, #7731, #7921, #8058, #9129, #9182

### Simulation and verify that tell the truth

Issues: #2622, #2630, #2631, #3371, #3013, #3014, #3017, #4125, #8109, #8500, #9248, #3534, #4128, #7598, #7599, #7602, #7975, #8939, #9011, #9045, #9079, #9081, #9089, #9121, #9158, #9159, #9227, #9265, #9267, #9268, #9323, #9409, #9420, #9424

### Finish a job in the app: import, setup, workspace

Issues: #661, #5911, #6159, #1119, #2428, #3016, #6106, #6302, #6360, #6518, #6646, #6717, #7165, #7391, #7550, #7551, #7562, #7695, #7696, #7698, #7700, #7883, #7946, #8249, #8277, #8278, #8640, #8744, #9300, #9301, #9302, #9303, #9304, #9305, #9306, #9456, #3677, #5292, #6587, #7017, #7038, #7171, #7527, #7529, #7530, #7536, #7561, #7631, #7726, #7730, #7738, #8321, #8776

### 3D pocket and finish

Issues: #3374, #939, #1893, #6133, #6509, #8072, #8126, #7079, #8686, #8688, #8975, #9251, #9254, #9423

### Turning and mill-turn

Issues: #4740, #8707, #9448

### Sheet cutting, nesting and EDM

Issues: #1500, #2613, #2614, #2615, #2616, #2617, #4580, #2164, #2409, #2702, #5101, #5103

### Multi-axis and rotary

Issues: #2628, #2592, #2824, #2826, #3015, #6460, #6467, #7407, #7479, #7511, #7565, #7574, #8166, #6022, #8169

### More machines and posts

Issues: #1886, #3071, #1915, #1916, #1964, #1967, #1971, #1980, #1982, #1983, #1985, #2573, #3101, #4293, #4419, #4631, #5200, #5410, #5576, #1972, #1975, #1981, #1987, #3735, #4113, #4647

### MCP, scripting and AI

Issues: #1948, #2165, #3826, #9362

### Release, CI and process

Issues: #72, #2605, #6065, #6728, #6057, #3049, #3415, #3416, #3417, #3418, #3419, #3420, #5853, #3437, #4660, #6343, #7748, #8788

### No subject yet

Issues: #8241

### Parked

- paused by the maintainer (P?): #681, #853, #1956, #1957, #1998, #3323, #5674, #5797, #5799, #7807, #9482, #9484, #9485, #9486
- needs research: #5985, #6292, #2557, #3239, #4245, #4304, #5157, #5406, #8365
- needs design first (P8, P9): #5, #6, #26, #27, #33, #93, #220, #485, #586, #589, #612, #637, #808, #832, #892, #893, #895, #896, #897, #924, #925, #928, #929, #976, #986, #987, #1039, #1041, #1052, #1132, #1414, #1590, #1763, #1918, #1955, #1974, #1984, #1986, #2228, #2399, #2401, #2402, #2404, #2405, #2406, #2408, #2582, #2922, #3074, #3075, #3200, #3201, #3202, #3376, #3593, #3941, #4257, #4284, #4285, #4305, #4306, #4307, #4446, #4447, #4479, #4525, #4591, #4592, #4593, #4594, #4595, #4597, #4637, #4638, #4639, #4640, #4641, #4642, #4831, #5116, #5162, #5163, #5234, #5272, #5314, #5433, #5554, #5555, #5556, #5557, #5559, #5596, #5602, #5615, #5761, #5764, #5765, #5884, #6015, #6109, #6119, #6465, #6513, #6574, #6643, #6652, #7229, #7630, #7632, #7633, #7634, #7635, #7636, #7637, #7638, #7669, #7673, #7674, #8155, #8164, #8167, #8308, #8326, #8441, #9047, #9178, #9225, #9234, #9005

## Proposed to close

- #3528 (duplicate of #5370): The asked tracking issues exist: #5370 (Slot) and #5371 (Chamfer).
- #4670 (duplicate of #2733): Bundle of #1592 and #2733 with one wording fix; both stay open in workflow-ui m3.
- #5203 (duplicate of #5200): Same Weihong NK105 request; #5200 covers post and machine file.
